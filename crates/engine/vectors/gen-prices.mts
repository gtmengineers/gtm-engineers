// The price list the app seeds (lib/server/credits.ts PRICE_SEED), copied as is into crates/engine/src/prices.json,
// which gtm_engine::ledger::ensure_prices seeds from. Offline: reads the file's text, imports nothing.
// Usage, from the Node app root (.pa-ref): tsx <this> <out.json> (usually crates/engine/src/prices.json)
import { readFileSync, writeFileSync } from "node:fs";
const src = readFileSync(process.cwd() + "/lib/server/credits.ts", "utf8");
const at = src.indexOf("export const PRICE_SEED"); const start = src.indexOf("= [", at) + 2; const end = src.indexOf("\n];", start) + 2;
if (at < 0 || end < start) throw new Error("PRICE_SEED not found");
const seed = new Function(`return ${src.slice(start, end)}`)() as [string, string, string, number, string, number][];
writeFileSync(process.argv[2]!, JSON.stringify(seed, null, 2) + "\n");
console.log(`${seed.length} prices`);
