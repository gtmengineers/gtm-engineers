// The chat-first app's data layer: every contract once (reads, then actions with the app's own samples, then the
// reads again so changes are recorded). The list comes from gen-contracts.ts.
import { readFileSync } from "node:fs";
const { calls, noSample } = JSON.parse(readFileSync(new URL("./contracts.json", import.meta.url), "utf8"));
export default async function (api) {
  const reads = calls.filter((c) => c.method === "GET"), acts = calls.filter((c) => c.method === "POST");
  for (const c of reads) await api.call("GET", c.path, { query: c.query });
  for (const c of acts) await api.call("POST", c.path, { body: c.body });
  for (const c of reads) await api.call("GET", c.path, { query: c.query });
  for (const n of noSample) api.note(n, "no sample request in the app's contracts list");
}
