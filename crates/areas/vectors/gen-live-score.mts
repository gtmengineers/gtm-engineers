// The live Content Score (lib/score.ts liveScore) on fixed drafts, for crates/areas/tests/live_score_vectors.rs.
// Run from .pa-ref: PROVIDER_MODE=mock npx tsx <abs path>/gen-live-score.mts > <abs path>/live-score.json
const S = await import(process.cwd() + "/lib/score.ts");
const serp = (n: number, words: number[], heads: number[], score?: number) => words.map((w, i) => ({ pos: i + 1, url: `https://site${n}-${i}.com/p`, title: `T${i}`, words: w, headings: heads[i] ?? 5, readable: i !== 2, excluded: i === 4, mine: i === 6, ...(score !== undefined ? { score: score + i } : {}) }));
const research = (n: number, words: number[], heads: number[], score?: number) => ({ serp: serp(n, words, heads, score), terms: [{ term: "contract management", min: 3, max: 8 }, { term: "renewal", min: 2, max: 6 }, { term: "clause", min: 1, max: 4 }, { term: "e-signature", min: 1, max: 3 }] });
const blocks = [
  [{ id: "a", kind: "h1", text: "Contract management software guide" }, { id: "b", kind: "p", text: "Contract management software keeps every renewal on time. It tracks each clause. Teams sign faster with e-signature." }, { id: "c", kind: "h2", text: "Why contract management matters" }, { id: "d", kind: "p", text: "Renewals slip when nobody owns them! This is a very long sentence that keeps going and going because the writer did not stop to think about the reader at all and it runs past thirty words easily." }, { id: "e", kind: "list", text: "1. Renewals\n2. Clauses" }, { id: "f", kind: "image", text: "" }, { id: "g", kind: "table", text: "| a | b |\n|---|---|" }, { id: "h", kind: "faq", text: "Q: What is it?\nA: Contract management." }],
  [{ id: "a", kind: "h1", text: "Something else" }, { id: "b", kind: "p", text: "Short." }],
  [],
];
const pages = [
  { keyword: "contract management software", research: research(1, [1200, 900, 1500, 1800, 700, 2100, 3000], [6, 4, 8, 9, 3, 12, 2]), outline: { meta: "x".repeat(140) } },
  { keyword: "contract management software", research: research(2, [600, 620, 610], [3, 3, 4], 70), outline: { meta: "short" } },
  { keyword: "renewal tracking", research: research(3, [], []) },
  { keyword: "renewal tracking" },
];
const facts = [[], [{ id: "f1", text: "x", source: "s", keys: ["renewal", "clause"] }, { id: "f2", text: "y", source: "s", keys: ["nothing here"] }]];
const out: any[] = [];
for (const p of pages) for (const b of blocks) for (const f of facts) for (const top of [3, 5]) for (const known of [undefined, 80]) out.push({ page: p, blocks: b, facts: f, top, known: known ?? null, out: S.liveScore(p as any, b as any, f as any, top, known) });
console.log(JSON.stringify(out));
