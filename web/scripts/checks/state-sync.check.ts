// Checks: teammates editing one company at once, and a server job writing meanwhile, never lose an edit. Runs the
// real save code (src/lib/state-sync.ts) against an in-memory /api/state with the same version rule as the real route.
// Run: npm run check:merge (web/). The menu bar panel and the main window save the same company the same way.
import assert from "node:assert/strict";

process.env.NEXT_PUBLIC_APP_MODE = "live";
(globalThis as any).window = { addEventListener() {} };

type Doc = { pages: { id: string; keyword: string; state: string }[]; voice: string };
const server = { doc: { pages: [{ id: "p1", keyword: "clm", state: "draft" }, { id: "p2", keyword: "contract ai", state: "scheduled" }], voice: "plain" } as Doc, version: 3 };
let conflicts = 0;

(globalThis as any).fetch = async (_url: string, init?: { method?: string; body?: string }) => {
  await new Promise((r) => setTimeout(r, 5));
  if (init?.method !== "PUT") return Response.json({ doc: structuredClone(server.doc), version: server.version, company: "c1" });
  const b = JSON.parse(init.body!);
  if (b.version !== server.version) { conflicts++; return Response.json({ conflict: true, doc: structuredClone(server.doc), version: server.version }, { status: 409 }); }
  server.doc = b.doc; server.version++;
  return Response.json({ version: server.version });
};

const { saveProblems, syncWithServer } = await import("../../src/lib/state-sync");

/** One browser: its own store, saving through the real sync code. */
function browser() {
  let doc: Doc | null = null; const subs = new Set<() => void>();
  syncWithServer<Doc>({ key: "gtm", get: () => doc!, replace: (d) => { doc = structuredClone(d); }, subscribe: (l) => { subs.add(l); return () => subs.delete(l); } });
  return { edit(fn: (d: Doc) => void) { doc = structuredClone(doc!); fn(doc); subs.forEach((l) => l()); }, get doc() { return doc!; } };
}
const settle = (ms = 2500) => new Promise((r) => setTimeout(r, ms));

const ann = browser(), bo = browser();
await settle(200);

// Ann edits a page, Bo adds one, at the same moment.
ann.edit((d) => { d.pages[0]!.keyword = "contract lifecycle management"; });
bo.edit((d) => { d.pages.push({ id: "p3", keyword: "redlining", state: "draft" }); });
// Meanwhile the server's job posts the scheduled page.
server.doc = structuredClone(server.doc); server.doc.pages[1]!.state = "published"; server.version++;
await settle();

assert.ok(conflicts > 0, "the saves really did collide");
assert.equal(server.doc.pages.find((p) => p.id === "p1")?.keyword, "contract lifecycle management", "Ann's edit kept");
assert.ok(server.doc.pages.some((p) => p.id === "p3"), "Bo's new page kept");
assert.equal(server.doc.pages.find((p) => p.id === "p2")?.state, "published", "the server job's change kept");

// Both screens end up showing the same, complete copy after their next save round.
ann.edit((d) => { d.voice = "warm"; });
await settle();
bo.edit((d) => { d.pages[0]!.state = "review"; });
await settle();
assert.equal(server.doc.voice, "warm");
assert.equal(server.doc.pages.find((p) => p.id === "p1")?.state, "review");
assert.equal(server.doc.pages.find((p) => p.id === "p1")?.keyword, "contract lifecycle management");
assert.deepEqual(bo.doc, server.doc, "Bo's screen has everything");

// The sign-in page (first check on 27 Dec: a new visitor's first screen said "Not saved yet: Sign in first"): nothing to
// save there, so nothing is sent and nothing is said. Once signed in, the company's copy comes first.
{
  const real = globalThis.fetch; let puts = 0, signedIn = false;
  (globalThis as any).fetch = async (u: string, init?: { method?: string }) => {
    if (init?.method === "PUT") puts++;
    return signedIn ? real(u, init as RequestInit) : Response.json({ error: "Sign in first" }, { status: 401 });
  };
  let doc: Doc = { pages: [], voice: "" }; let changed = () => {};
  syncWithServer<Doc>({ key: "swipe", get: () => doc, replace: (d) => { doc = structuredClone(d); }, subscribe: (l) => { changed = l; return () => {}; } });
  await settle(1500); changed(); await settle(1500);
  assert.equal(puts, 0, "signed out: nothing is sent");
  assert.deepEqual(saveProblems(), [], "signed out: no save message");
  signedIn = true; changed(); await settle(1500);
  assert.equal(doc.voice, "warm", "signed in: the company's copy");
  assert.equal(server.doc.voice, "warm", "never a blank over it");
  doc = { ...doc, voice: "bold" }; changed(); await settle(1500);
  assert.equal(server.doc.voice, "bold", "and saves go through again");
}

console.log(`state-sync: all checks passed (${conflicts} collisions merged)`);
process.exit(0);
