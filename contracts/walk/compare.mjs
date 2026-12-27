// Screen parity: two walk.mjs outputs compared pixel by pixel, page by page, at each width.
//
//   node compare.mjs --a <node screens> --b <rust screens> [--out <dir>] [--max 0.5]
//
// A page differs when the sizes differ or more than --max % of its pixels differ (pixelmatch, threshold 0.1, so
// antialiasing doesn't count). Writes <out>/<width>/<page>.png diff pictures and <out>/report.json; prints the list.
import { readFileSync, readdirSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { PNG } from "pngjs";
import pixelmatch from "pixelmatch";

const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const a = opt("--a"), b = opt("--b"), out = opt("--out", "screen-diff"), max = Number(opt("--max", "0.5"));
const rows = [];
for (const w of ["1440", "390"]) {
  if (!existsSync(join(a, w))) continue;
  mkdirSync(join(out, w), { recursive: true });
  for (const f of readdirSync(join(a, w)).filter((x) => x.endsWith(".png")).sort()) {
    const pb = join(b, w, f);
    if (!existsSync(pb)) { rows.push({ width: w, page: f, result: "missing on b" }); continue; }
    const A = PNG.sync.read(readFileSync(join(a, w, f))), B = PNG.sync.read(readFileSync(pb));
    if (A.width !== B.width || A.height !== B.height) {
      rows.push({ width: w, page: f, result: "size", a: `${A.width}x${A.height}`, b: `${B.width}x${B.height}` });
      continue;
    }
    const D = new PNG({ width: A.width, height: A.height });
    const n = pixelmatch(A.data, B.data, D.data, A.width, A.height, { threshold: 0.1 });
    const pct = (100 * n) / (A.width * A.height);
    if (pct > max) writeFileSync(join(out, w, f), PNG.sync.write(D));
    rows.push({ width: w, page: f, result: pct > max ? "differs" : "same", pct: Number(pct.toFixed(3)) });
  }
}
writeFileSync(join(out, "report.json"), JSON.stringify(rows, null, 1));
const bad = rows.filter((r) => r.result !== "same");
for (const r of bad) console.log(`${r.width} ${r.page} ${r.result}${r.pct !== undefined ? ` ${r.pct}%` : ""}${r.a ? ` ${r.a} vs ${r.b}` : ""}`);
console.log(`\n${rows.length} screens, ${rows.length - bad.length} same, ${bad.length} differ`);
