// Checks (24, 25): a save the server refuses or can't take is shown and retried, never silent; a big
// table's refresh keeps every loaded row; an export has every matching row or downloads nothing.
// Run: npm run check:merge -- trust (web/).
import assert from "node:assert/strict";

process.env.NEXT_PUBLIC_APP_MODE = "live";
(globalThis as any).window = { addEventListener() {} };

let mode: "ok" | "down" | "refuse" = "ok"; let version = 1; let saved: unknown = null;
(globalThis as any).fetch = async (_url: string, init?: { method?: string; body?: string }) => {
  await new Promise((r) => setTimeout(r, 2));
  if (init?.method !== "PUT") return Response.json({ doc: { n: 0 }, version, company: "c1" });
  if (mode === "down") return Response.json({ error: "Couldn't save. Your changes are kept here and retried." }, { status: 503 });
  if (mode === "refuse") return Response.json({ error: "You can look but not change things here" }, { status: 403 });
  saved = JSON.parse(init.body!).doc; version++;
  return Response.json({ version });
};

const sync = await import("../../src/lib/state-sync");
const paging = await import("../../src/components/outbound-table/paging");
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

let doc: { n: number } = { n: 0 }; const subs = new Set<() => void>();
sync.syncWithServer<{ n: number }>({ key: "gtm", get: () => doc, replace: (d) => { doc = structuredClone(d); }, subscribe: (l) => { subs.add(l); return () => subs.delete(l); } });
await wait(50);
const edit = (n: number) => { doc = { n }; subs.forEach((l) => l()); };

// The server is down: the problem shows, the change stays, and it goes through by itself once the server is back.
mode = "down"; edit(1); await wait(1000);
assert.equal(sync.saveProblems().length, 1, "a failed save is shown");
assert.equal(sync.saveProblems()[0]!.refused, false);
assert.equal(doc.n, 1, "the change stays on screen");
mode = "ok"; await wait(2500);
assert.equal(sync.saveProblems().length, 0, "cleared once saved");
assert.deepEqual(saved, { n: 1 });

// Refused (a viewer): shown as refused, not retried by itself; Undo my changes puts the saved copy back.
mode = "refuse"; edit(2); await wait(1000);
assert.equal(sync.saveProblems()[0]?.refused, true);
sync.discardUnsaved("gtm");
assert.equal(doc.n, 1, "the saved copy is back");
assert.equal(sync.saveProblems().length, 0);

// Paging: 1,234 rows on the server, pages of 500.
const ROWS = Array.from({ length: 1234 }, (_, i) => ({ id: `r${i}` }));
let failAt = -1;
const get = async (o: number, l: number) => (o === failAt ? null : { total: ROWS.length, rows: ROWS.slice(o, o + l) });
const v = await paging.reloadDepth(get, 900);
assert.equal(v?.rows.length, 900, "a refresh keeps the 900 rows loaded (not the first 500)");
assert.equal((await paging.fetchAllRows(get, ROWS.length)).length, 1234, "an export has every row");
failAt = 500;
await assert.rejects(paging.fetchAllRows(get, ROWS.length), (e: Error) => e instanceof paging.PartialExport && /500 of 1,234/.test(e.message), "a failed page stops the export");
assert.equal(await paging.reloadDepth(get, 900), null, "a failed page keeps the screen's rows");

console.log("trust: all checks passed");
process.exit(0);
