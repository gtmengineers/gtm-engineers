// Checks: two people (or a person and a server job) saving the same workspace both keep their changes.
// Run: npm run check:merge (web/)
import assert from "node:assert/strict";
import { merge3 } from "../../src/lib/merge3";

const base = {
  setup: "done", toast: null as string | null,
  context: { company: "Fernway", voice: "plain" },
  pages: [{ id: "p1", keyword: "clm", state: "draft" }, { id: "p2", keyword: "contract ai", state: "draft" }],
  competitors: [{ domain: "ironclad.com", on: true }],
  tags: ["a", "b"],
};

// Different fields: both kept.
let mine = { ...structuredClone(base), context: { company: "Fernway", voice: "warm" } };
let theirs = { ...structuredClone(base), setup: "website" };
let m = merge3(base, mine, theirs);
assert.equal(m.context.voice, "warm", "my edit kept");
assert.equal(m.setup, "website", "their edit kept");

// Same list, different items: a teammate adds a page while I edit another.
mine = structuredClone(base); mine.pages[0]!.state = "review";
theirs = structuredClone(base); theirs.pages.push({ id: "p3", keyword: "redlining", state: "draft" });
m = merge3(base, mine, theirs);
assert.deepEqual(m.pages.map((p) => [p.id, p.state]), [["p1", "review"], ["p2", "draft"], ["p3", "draft"]]);

// Same item, different fields: both kept (a post goes out while I fix its keyword).
mine = structuredClone(base); mine.pages[1]!.keyword = "contract AI tools";
theirs = structuredClone(base); theirs.pages[1]!.state = "published";
m = merge3(base, mine, theirs);
assert.deepEqual(m.pages[1], { id: "p2", keyword: "contract AI tools", state: "published" });

// Both add items: both kept, theirs first.
mine = structuredClone(base); mine.pages.push({ id: "pA", keyword: "mine", state: "draft" });
theirs = structuredClone(base); theirs.pages.push({ id: "pB", keyword: "theirs", state: "draft" });
assert.deepEqual(merge3(base, mine, theirs).pages.map((p) => p.id), ["p1", "p2", "pB", "pA"]);

// Removals: mine removes p1, they remove p2: both gone.
mine = structuredClone(base); mine.pages = mine.pages.filter((p) => p.id !== "p1");
theirs = structuredClone(base); theirs.pages = theirs.pages.filter((p) => p.id !== "p2");
assert.deepEqual(merge3(base, mine, theirs).pages, []);

// They removed an item I was editing: my work is kept.
mine = structuredClone(base); mine.pages[0]!.state = "review";
theirs = structuredClone(base); theirs.pages = theirs.pages.filter((p) => p.id !== "p1");
assert.deepEqual(merge3(base, mine, theirs).pages.map((p) => p.id), ["p2", "p1"]);

// Both changed the same field: the person typing now wins.
mine = { ...structuredClone(base), context: { company: "Fernway", voice: "warm" } };
theirs = { ...structuredClone(base), context: { company: "Fernway", voice: "formal" } };
assert.equal(merge3(base, mine, theirs).context.voice, "warm");

// Lists keyed by domain (competitors) and plain lists (tags) merge too.
mine = structuredClone(base); mine.competitors.push({ domain: "spotdraft.com", on: true }); mine.tags = ["a", "b", "c"];
theirs = structuredClone(base); theirs.competitors[0]!.on = false; theirs.tags = ["b"];
m = merge3(base, mine, theirs);
assert.deepEqual(m.competitors, [{ domain: "ironclad.com", on: false }, { domain: "spotdraft.com", on: true }]);
assert.deepEqual(m.tags, ["b", "c"], "they removed a, I added c");

// A field they deleted that I didn't touch stays deleted; one I added stays.
const b2 = { a: 1, b: 2 } as Record<string, number>;
assert.deepEqual(merge3(b2, { a: 1, b: 2, c: 3 }, { a: 1 }), { a: 1, c: 3 });

// Nothing changed on my side: the result is exactly theirs (no needless re-save).
assert.equal(merge3(base, structuredClone(base), theirs), theirs);

console.log("merge3: all checks passed");
