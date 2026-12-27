// Writes contracts.json: one request per contract in the chat-first app's own list (contracts/index.ts ALL_CONTRACTS):
// views GET /api/v/<id>, lists GET /api/l/<id>, item pages GET /api/t/<kind>/<sample>, actions POST /api/a/<name>
// with the app's own sample request (actions without one are listed, not called).
//   cd .pa-ref && npx tsx ../.dev/wt/contracts/requests-pa/gen-contracts.ts
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { ALL_CONTRACTS } from "../../../../.pa-ref/contracts/index";

type Call = { method: "GET" | "POST"; path: string; query?: Record<string, string>; body?: unknown; area: string };
const calls: Call[] = []; const noSample: string[] = [];
const q = (p?: Record<string, unknown>) => p ? Object.fromEntries(Object.entries(p).filter(([, v]) => v !== undefined).map(([k, v]) => [k, String(v)])) : undefined;
for (const a of ALL_CONTRACTS) {
  for (const [id, c] of Object.entries(a.views ?? {})) calls.push({ area: a.area, method: "GET", path: `/api/v/${id}`, query: q(c?.sample) });
  for (const [id, c] of Object.entries(a.lists ?? {})) calls.push({ area: a.area, method: "GET", path: `/api/l/${id}`, query: q(c?.sample) });
  for (const [kind, c] of Object.entries(a.things ?? {})) if (c?.sample) calls.push({ area: a.area, method: "GET", path: `/api/t/${kind}/${encodeURIComponent(c.sample)}` }); else noSample.push(`thing ${kind}`);
}
for (const a of ALL_CONTRACTS) for (const [name, c] of Object.entries(a.actions ?? {})) {
  if (c && "sample" in c && c.sample !== undefined) calls.push({ area: a.area, method: "POST", path: `/api/a/${name}`, body: c.sample });
  else noSample.push(`action ${name}`);
}
writeFileSync(join(__dirname, "contracts.json"), JSON.stringify({ calls, noSample }, null, 1));
console.log(`${calls.length} calls (${calls.filter((c) => c.method === "GET").length} reads, ${calls.filter((c) => c.method === "POST").length} actions); ${noSample.length} without a sample`);
