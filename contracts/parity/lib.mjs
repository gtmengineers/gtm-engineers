// The side-by-side check's toolkit (`cargo xtask parity <group>`). One database (the chat-first app's, from
// `cargo xtask pa up`), two identical companies: "Act A" is pressed through the app (A, port 3660), "Act B" through
// Rust (B, port 3662). Each act runs its jobs on its own side's worker only (the other is stopped), so a job is never
// run by the wrong side. Then every answer and every table the group names are compared after masking what can't
// match (fresh ids, times). A group is a folder here: seed.sql (makes "Act A" and "Act B") and check.mjs, which
// exports { presses(c), tables, kinds, rustTasks, norm? }.
import { execFileSync, spawn } from "node:child_process";
import { closeSync, existsSync, mkdirSync, openSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

export const A = "http://127.0.0.1:3660";
export const B = "http://127.0.0.1:3662";
const ROOT = process.env.PARITY_ROOT;            // the Rust repo (worktree)
const PA = process.env.PARITY_PA;                // the chat-first app's copy (.pa-ref)
const RUST = process.env.PARITY_BIN;             // the built gtm-server
const OUT = process.env.PARITY_OUT;              // scratch folder for logs, homes, cookies
export const DB = "postgres://postgres@127.0.0.1:54391/pipeline";
const pg = createRequire(join(PA, "package.json"))("pg");

/** Runs SQL on the app's database; returns the rows. */
export async function sql(q, params = []) {
  const c = new pg.Client({ connectionString: DB });
  await c.connect();
  try {
    await c.query("set search_path to pipeline, public");
    const r = await c.query(q, params);
    return [].concat(r).flatMap((x) => x.rows ?? []);
  } finally {
    await c.end();
  }
}

/* ------------------------------------------------------------------ processes */

const PIDS = join(OUT, "pids.json");
const pids = () => (existsSync(PIDS) ? JSON.parse(readFileSync(PIDS, "utf8")) : {});
const savePid = (name, pid) => writeFileSync(PIDS, JSON.stringify({ ...pids(), [name]: pid }));
const alive = (pid) => { try { process.kill(pid, 0); return true; } catch { return false; } };

/** The shared settings both sides run with (as `cargo xtask pa up` runs the app): local sign-in, mock data. */
function baseEnv(home) {
  mkdirSync(home, { recursive: true });
  return {
    PATH: process.env.PATH, HOME: home, DATABASE_URL: DB, AUTH_MODE: "local", APP_MODE: "live", NODE_ENV: "production",
    APP_URL: A, ADMIN_EMAILS: "owner@example.com", COMPANY_NAME: "My company", DESKTOP_LOCAL: "1", GTM_DESKTOP: "1",
    ABM_SECRET_KEY: "replay-abm-secret-key-0000000000000000", GEN_KEYS_SECRET: "replay-gen-keys-secret-00000000000000",
    WRITER: "demo", SIGNIN_LINK_ON_SCREEN: "1", PROVIDER_MODE: "mock", GTM_TELEMETRY: "off",
  };
}
function start(name, cmd, args, env, cwd) {
  stop(name);
  const log = openSync(join(OUT, `${name}.log`), "a");
  const p = spawn(cmd, args, { cwd, env, stdio: ["ignore", log, log], detached: true });
  closeSync(log);
  p.unref();
  savePid(name, p.pid);
  return p.pid;
}
/** Stops one of the processes this check started (never anything else). */
export function stop(name) {
  const pid = pids()[name];
  if (pid && alive(pid)) { try { process.kill(-pid, "SIGTERM"); } catch { try { process.kill(pid, "SIGTERM"); } catch { /* gone */ } } }
  savePid(name, null);
}
async function waitFor(url, what) {
  for (let i = 0; i < 300; i++) {
    try { const r = await fetch(url); if (r.status < 500) return; } catch { /* not yet */ }
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error(`${what} didn't start: see ${OUT}`);
}

/** The app's chat-first worker (pipeline/b/worker.ts; `pa up` starts the older one). The loader skips stylesheets:
 *  the app's worker otherwise crashes importing its actions list (an app bug). */
export function startAppWorker(extra = {}) {
  const imports = [join(ROOT, "contracts/parity/cssload/register.mjs"), ...(extra.imports ?? [])].map((f) => `--import file://${f}`).join(" ");
  const env = { ...baseEnv(join(OUT, "pa-home")), QUEUE_MODE: "graphile", NODE_OPTIONS: imports, ...(extra.env ?? {}) };
  start("app-worker", "node", ["node_modules/.bin/tsx", "pipeline/b/worker.ts"], env, PA);
}
/** Rust's server on 3662, routes and screens all Rust, no upstream. */
export async function startRust() {
  const env = { ...baseEnv(join(OUT, "rust-home")), UPLOADS_DIR: join(OUT, "rust-uploads"), PORT: "3662", UPSTREAM: "off", SCREENS: "rust", RUST_ROUTES: "all" };
  start("rust", RUST, [], env, ROOT);
  await waitFor(`${B}/api/health`, "Rust's server");
}
/** Rust's worker, only the named tasks (b_run runs the chat-first jobs). */
export function startRustWorker(tasks, extra = {}) {
  const env = { ...baseEnv(join(OUT, "rust-home")), UPLOADS_DIR: join(OUT, "rust-uploads"), WORKER_ONLY: tasks.join(","), ...extra };
  start("rust-worker", RUST, ["worker"], env, ROOT);
}
export function stopAll() { for (const n of Object.keys(pids())) stop(n); }

/* ------------------------------------------------------------------ people and companies */

async function call(base, path, cookie, body, method = "POST", headers = {}, redirect = "follow") {
  const r = await fetch(base + path, {
    redirect,
    method, headers: { ...(cookie ? { cookie } : {}), "content-type": "application/json", origin: base, ...headers },
    body: method === "GET" || body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body),
    // A press that never answers fails the check instead of holding the shared lock for ever.
    signal: AbortSignal.timeout(90_000),
  }).catch((e) => { throw new Error(`${method} ${path} on ${base} didn't answer in 90 s (${e.name})`); });
  const t = await r.text();
  let j; try { j = JSON.parse(t); } catch { j = t; }
  // redirect: "manual" (a group's `redirect`): a redirect is compared by where it goes.
  if (r.status >= 300 && r.status < 400) j = { location: r.headers.get("location") };
  return { status: r.status, cc: r.headers.get("cache-control"), j };
}
/** A session cookie for this person (local sign-in: the link comes back on screen). Works on both sides. */
export async function signIn(email) {
  const f = join(OUT, `cookie-${email}`);
  if (existsSync(f)) { const c = readFileSync(f, "utf8"); const r = await fetch(`${A}/api/auth/companies`, { headers: { cookie: c } }); if (r.status === 200) return c; }
  const r = await call(A, "/api/auth/email", "", { email });
  const token = new URL(r.j.link).searchParams.get("token");
  const s = await fetch(`${A}/api/auth/link`, { method: "POST", headers: { "content-type": "application/json", origin: A }, body: JSON.stringify({ token }) });
  const c = (s.headers.get("set-cookie") || "").split(";")[0];
  writeFileSync(f, c);
  return c;
}
const switchTo = (cookie, id) => fetch(`${A}/api/auth/companies`, { method: "POST", headers: { cookie, "content-type": "application/json", origin: A }, body: JSON.stringify({ companyId: id }) });

/** Waits until this company has no queued or running jobs of these kinds (LIKE patterns). False after 30 s. */
export async function settle(id, kinds) {
  for (let i = 0; i < 150; i++) {
    const [{ n }] = await sql(`select count(*)::int as n from jobs where company_id = $1 and state in ('queued', 'running') and kind like any($2)`, [id, kinds]);
    if (!n) return true;
    await new Promise((r) => setTimeout(r, 200));
  }
  return false;
}

/** Masks what can't match between the two companies: their ids, fresh uuids, link tokens, ms-stamped ids. */
export function norm(x, c, extra = (s) => s) {
  let s = JSON.stringify(x ?? null);
  for (const [k, v] of Object.entries(c.mask ?? {})) if (v) s = s.replaceAll(v, `<${k}>`);
  s = s.replace(/token=[A-Za-z0-9_-]+/g, "token=<t>")
    .replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g, (u) => (c.people?.includes(u) ? u : "<uuid>"))
    .replace(/tr-(a\d)-\d+/g, "tr-$1-<t>");
  return JSON.parse(extra(s));
}

/* ------------------------------------------------------------------ the check */

/** Runs a group's check: seed, Act A on the app, Act B on Rust, compare. Returns { checks, diffs, lines }. */
export async function check(group) {
  const dir = join(ROOT, "contracts/parity", group);
  const g = await import(join(dir, "check.mjs"));
  await sql(readFileSync(join(dir, "seed.sql"), "utf8"));
  const people = { o: await signIn("owner@example.com"), x: "" };
  for (const [k, email] of Object.entries(g.people ?? {})) people[k] = await signIn(email);
  const ids = await sql(`select id::text as id, email from users where email = any($1)`, [["owner@example.com", ...Object.values(g.people ?? {})]]);
  const runs = {};
  for (const [act, base] of [["Act A", A], ["Act B", B]]) {
    // Only this side's worker runs jobs during its act.
    stop("app-worker"); stop("rust-worker");
    if (act === "Act A") startAppWorker(g.appWorker); else startRustWorker(g.rustTasks ?? ["b_run"], g.rustWorkerEnv);
    const [{ id }] = await sql(`select id::text as id from workspaces where name = $1`, [act]);
    const c = { id, act, people: ids.map((x) => x.id), mask: { co: id, ...(g.mask ? await g.mask(id, sql) : {}) } };
    if (g.before) await g.before(c, sql);
    for (const k of Object.keys(people)) if (people[k]) await switchTo(people[k], id);
    const out = [];
    for (const [who, action, body, wait, method, headers] of g.presses(c)) {
      const path = action.startsWith("/") ? action : `/api/a/${action}`;
      const r = await call(base, path, people[who], body, method ?? "POST", headers, g.redirect);
      const settled = wait ? await settle(id, g.kinds ?? ["%"]) : true;
      out.push({ who, action, body, status: r.status, cc: r.status === 200 ? r.cc : null, j: norm(r.j, c, g.norm), settled });
    }
    runs[act] = { c, out };
  }
  stop("app-worker"); stop("rust-worker");
  // Every answer in full, for reading a difference past the printed 800 characters.
  writeFileSync(join(OUT, `${group}-runs.json`), JSON.stringify({ app: runs["Act A"].out, rust: runs["Act B"].out }));
  const lines = [];
  let checks = 0, diffs = 0;
  const a = runs["Act A"].out, b = runs["Act B"].out;
  for (let i = 0; i < a.length; i++) {
    checks++;
    const x = a[i], y = b[i];
    if (x.status !== y.status || x.cc !== y.cc || x.settled !== y.settled || JSON.stringify(x.j) !== JSON.stringify(y.j)) {
      diffs++;
      lines.push(`DIFF ${x.who} ${x.action} ${JSON.stringify(x.body ?? null).slice(0, 160)}`,
        `  app  ${x.status} ${x.cc} ${x.settled} ${JSON.stringify(x.j).slice(0, 800)}`,
        `  rust ${y.status} ${y.cc} ${y.settled} ${JSON.stringify(y.j).slice(0, 800)}`);
    }
  }
  for (const [t, q] of Object.entries(g.tables ?? {})) {
    checks++;
    const [x, y] = await Promise.all(["Act A", "Act B"].map(async (k) => norm(await sql(q.replaceAll("$C", runs[k].c.id)), runs[k].c, g.norm)));
    if (JSON.stringify(x) !== JSON.stringify(y)) {
      diffs++;
      const xs = x.map((r) => JSON.stringify(r)), ys = y.map((r) => JSON.stringify(r));
      lines.push(`DIFF table ${t}`,
        `  only app:  ${xs.filter((r) => !ys.includes(r)).join("\n             ").slice(0, 3000)}`,
        `  only rust: ${ys.filter((r) => !xs.includes(r)).join("\n             ").slice(0, 3000)}`);
    }
  }
  return { checks, diffs, lines };
}
