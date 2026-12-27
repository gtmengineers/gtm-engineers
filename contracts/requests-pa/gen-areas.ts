// Writes crates/areas/src/b/contracts.json: each area's view, list and item-page ids, from the chat-first app's own
// contracts list (ALL_CONTRACTS). The live channel turns a whole-area signal into these keys.
//   cd .pa-ref && npx tsx ../.dev/wt/contracts/requests-pa/gen-areas.ts
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { ALL_CONTRACTS } from "../../../../.pa-ref/contracts/index";
const out = ALL_CONTRACTS.map((a) => ({ area: a.area, views: Object.keys(a.views ?? {}), lists: Object.keys(a.lists ?? {}), things: Object.keys(a.things ?? {}) }));
writeFileSync(join(__dirname, "../../crates/areas/src/b/contracts.json"), JSON.stringify(out, null, 1) + "\n");
console.log(out.length, "areas");
