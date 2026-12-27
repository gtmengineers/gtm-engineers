// Every contract the Rust server answers must be sent to it: listed in data-live.txt (or its area, "outbound.*"), or
// named in data-demo-only.txt on purpose. Otherwise the screen quietly talks to the built-in demo on a real company:
// a switch says "Saved" and nothing is kept.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
const here = (p) => new URL(p, import.meta.url).pathname;
const words = (f) => new Set(readFileSync(here(f), "utf8").split(/[\n,]/).map((x) => x.replace(/#.*/, "").trim()).filter(Boolean));
const live = words("../data-live.txt"), demo = words("../data-demo-only.txt");
const isLive = (id) => live.has(id) || live.has(`${id.split(".")[0]}.*`);
const ids = new Set();
for (const f of readdirSync(here("../src/contracts"))) {
  if (!f.endsWith(".ts")) continue;
  for (const m of readFileSync(here(`../src/contracts/${f}`), "utf8").matchAll(/^\s*"([a-z]+(?:\.[A-Za-z]+)+)":\s*[A-Z{]/gm)) ids.add(m[1]);
}
let rust = "";
const walk = (d) => { for (const f of readdirSync(d)) { const p = join(d, f); if (statSync(p).isDirectory()) walk(p); else if (p.endsWith(".rs")) rust += readFileSync(p, "utf8"); } };
walk(here("../../crates"));
const bad = [...ids].filter((id) => rust.includes(`"${id}"`) && !isLive(id) && !demo.has(id)).sort();
if (bad.length) {
  console.error(`check:live-ids failed: the server answers these, but the screens send them to the demo:\n  ${bad.join("\n  ")}\nAdd each to web/data-live.txt (or, if the demo answer is meant, to web/data-demo-only.txt).`);
  process.exit(1);
}
// An agent's header view (addViews) that reads a contract on every company must read the company's own: one that
// neither goes to the server nor shows a live screen for a real company showed the demo's figures to everyone (Chief › Dashboard said "Pipeline created $1.24M · HubSpot" on a brand-new company).
const src = []; const walkSrc = (d) => { for (const f of readdirSync(d)) { const p = join(d, f); if (statSync(p).isDirectory()) walkSrc(p); else if (/\.tsx?$/.test(p)) src.push(p); } };
walkSrc(here("../src"));
const demoViews = [];
for (const f of src) {
  const s = readFileSync(f, "utf8"); if (!s.includes("addViews(")) continue;
  for (const m of s.matchAll(/^\s*\{ id: "[^"]+",[^\n]*contract: "([^"]+)"[^\n]*$/gm)) {
    const gated = /liveCompany\(\)|own\(|live[A-Z]\w*View\(/.test(m[0]);
    if (!gated && !isLive(m[1]) && !demo.has(m[1])) demoViews.push(`${m[1]} (${f.split("/src/")[1]})`);
  }
}
if (demoViews.length) {
  console.error(`check:live-ids failed: these views show the demo's data on a real company:\n  ${demoViews.join("\n  ")}\nServe the contract from the server (and list it in web/data-live.txt), or draw a live screen for a real company.`);
  process.exit(1);
}
console.log(`check:live-ids ok (${ids.size} contracts)`);
