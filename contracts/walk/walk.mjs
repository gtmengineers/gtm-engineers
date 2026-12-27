// Opens every page of the OSS app (contracts/pages.csv) at 1440 and 390 px: screenshots for stage 6's pixel
// comparison (step 1.6) and, through the capture proxy, the API calls each page makes (step 1.2b).
//
//   node walk.mjs [--base http://127.0.0.1:3601] [--out ../screens] [--only <path prefix>]
//
// Uses the installed Google Chrome (no browser download). Writes <out>/<width>/<page>.png and <out>/walk.json.
import { chromium } from "playwright";
import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const opt = (name, dflt) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : dflt;
};
const base = opt("--base", "http://127.0.0.1:3601");
const out = opt("--out", join(here, "..", "screens"));
const only = opt("--only", "");

// Minimal CSV reader (handles quoted fields).
function parseCsv(text) {
  const rows = [];
  let row = [], field = "", quoted = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '"' && text[i + 1] === '"') { field += '"'; i++; }
      else if (c === '"') quoted = false;
      else field += c;
    } else if (c === '"') quoted = true;
    else if (c === ",") { row.push(field); field = ""; }
    else if (c === "\n") { row.push(field); rows.push(row); row = []; field = ""; }
    else if (c !== "\r") field += c;
  }
  if (field || row.length) { row.push(field); rows.push(row); }
  const [head, ...body] = rows;
  return body.filter((r) => r.length === head.length).map((r) => Object.fromEntries(head.map((h, i) => [h, r[i]])));
}

const pages = parseCsv(readFileSync(join(here, "..", "pages.csv"), "utf8")).filter((p) => p.sample_url.startsWith(only));
const widths = [
  { name: "1440", width: 1440, height: 900 },
  { name: "390", width: 390, height: 844 },
];
const fileName = (url) => (url === "/" ? "_root" : url.slice(1).replace(/[/?&=]/g, "__"));

const browser = await chromium.launch({ channel: "chrome", headless: true });
const report = [];
for (const w of widths) {
  mkdirSync(join(out, w.name), { recursive: true });
  const ctx = await browser.newContext({ viewport: { width: w.width, height: w.height }, reducedMotion: "reduce", timezoneId: "America/New_York", locale: "en-US",
    // Uncompressed answers: the capture proxy can only record bodies it can read.
    extraHTTPHeaders: { "accept-encoding": "identity" } });
  for (const p of pages) {
    const page = await ctx.newPage();
    const errors = [];
    const failed = [];
    const api = [];
    page.on("console", (m) => m.type() === "error" && errors.push(m.text().slice(0, 300)));
    page.on("pageerror", (e) => errors.push(`pageerror: ${String(e.message).slice(0, 300)}`));
    page.on("response", (r) => {
      const u = new URL(r.url());
      if (u.pathname.startsWith("/api/")) {
        api.push(`${r.request().method()} ${u.pathname} ${r.status()}`);
        if (r.status() >= 500) failed.push(`${r.request().method()} ${u.pathname} ${r.status()}`);
      }
    });
    let status = 0;
    const started = Date.now();
    try {
      const res = await page.goto(base + p.sample_url, { waitUntil: "networkidle", timeout: 30_000 });
      status = res?.status() ?? 0;
      await page.waitForTimeout(300);
      await page.screenshot({ path: join(out, w.name, `${fileName(p.sample_url)}.png`), fullPage: true, animations: "disabled" });
    } catch (e) {
      errors.push(`walk: ${String(e.message).split("\n")[0]}`);
    }
    report.push({ width: w.name, path: p.path, url: p.sample_url, status, ms: Date.now() - started, api, failed, errors });
    process.stdout.write(`${w.name} ${status} ${p.sample_url}${failed.length ? `  [${failed.length} API 5xx]` : ""}${errors.length ? `  [${errors.length} errors]` : ""}\n`);
    await page.close();
  }
  await ctx.close();
}
await browser.close();
writeFileSync(join(out, "walk.json"), JSON.stringify(report, null, 1));
const bad = report.filter((r) => r.status >= 500 || r.failed.length || r.status === 0);
console.log(`\n${report.length} page views, ${bad.length} with a 5xx or no answer, ${report.filter((r) => r.errors.length).length} with console errors`);
