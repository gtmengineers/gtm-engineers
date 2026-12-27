// Node's schedule timing (pipeline/schedules/engine.ts: DEFAULT_TZ … describe) cut out of the file as is and run
// without the rest of the module (no database). Run from the repository root:
// env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/areas/vectors/gen-schedules.mjs
import { createRequire } from "node:module";
import { readFileSync, writeFileSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
const require = createRequire(import.meta.url);
require("../../../.pa-ref/node_modules/tsx/dist/cjs/index.cjs");
const src = readFileSync(".pa-ref/pipeline/schedules/engine.ts", "utf8");
const body = src.slice(src.indexOf("export const DEFAULT_TZ"), src.indexOf("export async function estimateFor"));
const dir = mkdtempSync(join(tmpdir(), "sched-"));
const types = src.slice(src.indexOf("export type Every"), src.indexOf("export type Def"));
writeFileSync(join(dir, "t.ts"), `import { fmtClock } from ${JSON.stringify(process.cwd() + "/.pa-ref/lib/dates.ts")};\n${types}\n${body}\nexport { validTz };\n`);
const { nextAt, describe } = require(join(dir, "t.ts"));
let s = 20261218; const rnd = () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 2 ** 32);
const pick = (a) => a[Math.floor(rnd() * a.length)];
const zones = ["America/New_York", "America/Los_Angeles", "Europe/London", "Asia/Kolkata", "Australia/Sydney", "UTC", "Not/AZone"];
const every = ["night", "2xweek", "week", "2weeks", "month", "3months"];
const times = ["00:00", "02:30", "06:00", "09:15", "10:30", "23:59", "12:00"];
// Around the 2026/2027 clock changes (US 8 Mar / 1 Nov, EU 29 Mar / 25 Oct, AU 5 Apr / 4 Oct) and anywhere in two years.
const hot = ["2026-03-08T06:00:00Z", "2026-11-01T05:30:00Z", "2026-03-29T00:30:00Z", "2026-10-25T00:30:00Z", "2026-04-04T15:00:00Z", "2026-10-03T16:00:00Z", "2026-12-31T23:59:00Z", "2027-02-28T12:00:00Z"];
const out = [];
for (let i = 0; i < 4000; i++) {
  const c = { every: pick(every), time: pick(times), tz: pick(zones) };
  if (rnd() < 0.8) c.weekday = Math.floor(rnd() * 7);
  if (rnd() < 0.5) c.nth = 1 + Math.floor(rnd() * 4);
  const base = i % 3 === 0 ? Date.parse(pick(hot)) + Math.floor((rnd() - 0.5) * 3 * 864e5) : Date.parse("2026-01-01T00:00:00Z") + Math.floor(rnd() * 730 * 864e5);
  const after = new Date(base);
  const last = rnd() < 0.5 ? null : new Date(base - Math.floor(rnd() * 100 * 864e5));
  out.push({ cadence: c, after: after.toISOString(), last: last?.toISOString() ?? null, next: nextAt(c, after, last).toISOString(), describe: describe(c) });
}
writeFileSync(new URL("schedules.json", import.meta.url), JSON.stringify(out) + "\n");
console.log(out.length, "vectors");
