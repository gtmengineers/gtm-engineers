// Runs the per-route request scripts against a server (normally the rust-anything capture proxy in front of the
// OSS app), so every route gets recorded cases..
//
//   node contracts/requests/run.mjs [--base http://127.0.0.1:3601] [area ...]
//
// Each `<area>.mjs` next to this file exports `default async function (api)` and uses:
//   await api.call(method, path, { body, headers, query, form, expect })  -> { status, json, text, headers }
//   api.note(path, why)        a route that can't be called safely here (goes to MISSING.md)
//   api.ws                     the workspace id of the local (no sign-in) mode
// Calls run in order, so a script can create a thing, read it, change it and delete it.
import { readdirSync, writeFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const baseAt = args.indexOf("--base");
const base = baseAt >= 0 ? args.splice(baseAt, 2)[1] : "http://127.0.0.1:3601";
const dirAt = args.indexOf("--dir");
const dir = dirAt >= 0 ? join(here, "..", args.splice(dirAt, 2)[1]) : here;
const only = new Set(args);

// The chat-first app signs people in (AUTH_MODE=local): with SIGNIN_EMAIL set, ask for a link as that person and use
// it, then send the session cookie on every call.
let cookie = "";
if (process.env.SIGNIN_EMAIL) {
  const r = await fetch(new URL("/api/auth/email", base), { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ email: process.env.SIGNIN_EMAIL, next: "/agent" }) });
  const { link } = await r.json();
  if (!link) throw new Error(`no sign-in link (${r.status}): set SIGNIN_LINK_ON_SCREEN=1 on the app`);
  const t = new URL(link).searchParams.get("token");
  const s = await fetch(new URL("/api/auth/link", base), { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ token: t }) });
  cookie = (s.headers.getSetCookie?.() ?? []).map((c) => c.split(";")[0]).join("; ");
  if (!cookie) throw new Error(`sign-in didn't set a cookie (${s.status})`);
  console.log(`signed in as ${process.env.SIGNIN_EMAIL}`);
}

const results = [];
const missing = [];

function makeApi(area) {
  return {
    ws: process.env.WORKSPACE_ID ?? null,
    note(path, why) {
      missing.push({ area, path, why });
    },
    async call(method, path, opts = {}) {
      const url = new URL(path, base);
      for (const [k, v] of Object.entries(opts.query ?? {})) url.searchParams.set(k, String(v));
      // Uncompressed answers: the capture proxy can only record bodies it can read.
      const headers = { "accept-encoding": "identity", ...(cookie ? { cookie } : {}), ...(opts.headers ?? {}) };
      let body;
      if (opts.form) {
        body = new FormData();
        for (const [k, v] of Object.entries(opts.form)) body.append(k, v);
      } else if (opts.body !== undefined) {
        body = typeof opts.body === "string" ? opts.body : JSON.stringify(opts.body);
        headers["content-type"] ??= "application/json";
      }
      const started = Date.now();
      let res;
      try {
        res = await fetch(url, { method, headers, body, redirect: "manual" });
      } catch (e) {
        results.push({ area, method, path, status: "network-error", error: e.message });
        return { status: 0, json: null, text: "", headers: {} };
      }
      const text = await res.text();
      let json = null;
      try {
        json = JSON.parse(text);
      } catch {}
      const ok = opts.expect ? [].concat(opts.expect).includes(res.status) : res.status < 500;
      results.push({ area, method, path: url.pathname, status: res.status, ms: Date.now() - started, ok });
      return { status: res.status, json, text, headers: Object.fromEntries(res.headers) };
    },
  };
}

const files = readdirSync(dir).filter((f) => f.endsWith(".mjs") && f !== "run.mjs").sort();
for (const f of files) {
  const area = f.replace(/\.mjs$/, "");
  if (only.size && !only.has(area)) continue;
  const mod = await import(join(dir, f));
  try {
    await mod.default(makeApi(area));
  } catch (e) {
    results.push({ area, method: "-", path: "-", status: "script-error", error: String(e?.stack ?? e).slice(0, 500) });
  }
  const mine = results.filter((r) => r.area === area);
  console.log(`${area}: ${mine.length} calls, ${mine.filter((r) => r.ok === false || typeof r.status !== "number").length} unexpected`);
}

const out = join(here, "..", "requests-out");
mkdirSync(out, { recursive: true });
writeFileSync(join(out, "results.json"), JSON.stringify(results, null, 1));
writeFileSync(
  join(out, "MISSING.md"),
  "# Routes not called by the request scripts\n\n| Area | Path | Why |\n|---|---|---|\n" +
    missing.map((m) => `| ${m.area} | \`${m.path}\` | ${m.why} |`).join("\n") + "\n",
);
const bad = results.filter((r) => r.ok === false || typeof r.status !== "number");
console.log(`\n${results.length} calls, ${bad.length} unexpected, ${missing.length} routes noted as not callable`);
for (const r of bad.slice(0, 40)) console.log(`  ${r.area} ${r.method} ${r.path} -> ${r.status} ${r.error ?? ""}`);
