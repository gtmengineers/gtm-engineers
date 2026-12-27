// Memory/CPU soak of a running app (later stages reuse it for Rust).
//
//   node contracts/soak/soak.mjs --hours 24 --label node-baseline --pids web=123,worker=456 --pg-port 54371 \
//        [--load "node contracts/walk/walk.mjs --base http://127.0.0.1:3600 --out .dev/soak-screens"] \
//        [--load "node contracts/requests/run.mjs --base http://127.0.0.1:3600"] [--snap-at 1]
//
// Every minute: RSS and CPU% of each named pid plus all its descendants, and of every Postgres process on the
// port. Load commands run one after another in a loop with a 30 s pause. At --snap-at hours and at the end, sends
// SIGUSR2 to the Node pids (start them with NODE_OPTIONS=--heapsnapshot-signal=SIGUSR2 to get heap snapshots).
// Output: contracts/soak/<label>/samples.csv and summary.md.
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, appendFileSync, writeFileSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const all = (n) => argv.flatMap((a, i) => (a === n ? [argv[i + 1]] : []));
const one = (n, d) => all(n)[0] ?? d;
const hours = Number(one("--hours", "24"));
const label = one("--label", "run");
const snapAt = Number(one("--snap-at", "1"));
const pgPort = one("--pg-port", "");
const named = Object.fromEntries(one("--pids", "").split(",").filter(Boolean).map((kv) => kv.split("=")).map(([k, v]) => [k, Number(v)]));
const loads = all("--load");
const dir = join(here, label);
mkdirSync(dir, { recursive: true });
const csv = join(dir, "samples.csv");
writeFileSync(csv, "minute,name,rss_mb,cpu_pct,procs\n");

function table() {
  const out = execFileSync("ps", ["-axo", "pid=,ppid=,rss=,%cpu=,command="], { encoding: "utf8" });
  return out.trim().split("\n").map((l) => {
    const m = l.trim().match(/^(\d+)\s+(\d+)\s+(\d+)\s+([\d.]+)\s+(.*)$/);
    return m && { pid: +m[1], ppid: +m[2], rss: +m[3], cpu: +m[4], cmd: m[5] };
  }).filter(Boolean);
}
function tree(rows, root) {
  const ids = new Set([root]);
  let grew = true;
  while (grew) {
    grew = false;
    for (const r of rows) if (!ids.has(r.pid) && ids.has(r.ppid)) { ids.add(r.pid); grew = true; }
  }
  return rows.filter((r) => ids.has(r.pid));
}
function pgRows(rows) {
  if (!pgPort) return [];
  let master = 0;
  try {
    master = Number(execFileSync("lsof", ["-t", `-iTCP:${pgPort}`, "-sTCP:LISTEN"], { encoding: "utf8" }).trim().split("\n")[0]);
  } catch { return []; }
  return master ? tree(rows, master) : [];
}

const started = Date.now();
const end = started + hours * 3600_000;
let snapped = false;
let stopLoad = false;
const snap = (why) => {
  for (const [name, pid] of Object.entries(named)) {
    for (const r of tree(table(), pid).filter((r) => /node|next-server/.test(r.cmd))) {
      try { process.kill(r.pid, "SIGUSR2"); console.log(`heap snapshot asked (${why}): ${name} pid ${r.pid}`); } catch {}
    }
  }
};

async function loadLoop() {
  while (!stopLoad && loads.length) {
    for (const cmd of loads) {
      if (stopLoad) return;
      await new Promise((res) => {
        const p = spawn("sh", ["-c", cmd], { stdio: ["ignore", "ignore", "ignore"] });
        p.on("exit", res);
      });
      await new Promise((r) => setTimeout(r, 30_000));
    }
  }
}
const loading = loadLoop();

while (Date.now() < end) {
  const minute = Math.round((Date.now() - started) / 60_000);
  const rows = table();
  const groups = { ...Object.fromEntries(Object.entries(named).map(([n, pid]) => [n, tree(rows, pid)])), postgres: pgRows(rows) };
  for (const [name, rs] of Object.entries(groups)) {
    if (!rs.length) continue;
    const rss = rs.reduce((a, r) => a + r.rss, 0) / 1024;
    const cpu = rs.reduce((a, r) => a + r.cpu, 0);
    appendFileSync(csv, `${minute},${name},${rss.toFixed(1)},${cpu.toFixed(1)},${rs.length}\n`);
  }
  if (!snapped && Date.now() - started >= snapAt * 3600_000) { snap(`${snapAt} h`); snapped = true; }
  await new Promise((r) => setTimeout(r, 60_000));
}
snap("end");
stopLoad = true;
await loading;

// Summary: first hour average vs last hour average, peak, growth per hour.
const lines = readFileSync(csv, "utf8").trim().split("\n").slice(1).map((l) => l.split(","));
const names = [...new Set(lines.map((l) => l[1]))];
let md = `# Soak: ${label}\n\n${hours} h, started ${new Date(started).toISOString()}\n\n| Process | RSS first hour (MB) | RSS last hour (MB) | Peak (MB) | Growth per hour (MB) | Avg CPU % |\n|---|---|---|---|---|---|\n`;
const avg = (xs) => xs.reduce((a, b) => a + b, 0) / Math.max(xs.length, 1);
for (const n of names) {
  const s = lines.filter((l) => l[1] === n).map((l) => ({ m: +l[0], rss: +l[2], cpu: +l[3] }));
  const last = s.at(-1)?.m ?? 0;
  const first = avg(s.filter((x) => x.m < 60).map((x) => x.rss));
  const lastH = avg(s.filter((x) => x.m > last - 60).map((x) => x.rss));
  const peak = Math.max(...s.map((x) => x.rss));
  const growth = last > 60 ? (lastH - first) / ((last - 30) / 60) : 0;
  md += `| ${n} | ${first.toFixed(0)} | ${lastH.toFixed(0)} | ${peak.toFixed(0)} | ${growth.toFixed(1)} | ${avg(s.map((x) => x.cpu)).toFixed(1)} |\n`;
}
writeFileSync(join(dir, "summary.md"), md);
console.log(md);
