// Node's competitor-research brand test and LinkedIn page metrics on fixed inputs, for
// crates/areas/tests/competitor_research.rs. readPage is module-private: its source (with formatOf, num, clip) is cut
// from linkedin-research.ts, compiled with esbuild and run with a stand-in for the paid call.
import { readFileSync, writeFileSync } from "node:fs";
const { transformSync } = (await import(process.cwd() + "/node_modules/esbuild/lib/main.js")).default as typeof import("esbuild");
const R = await import(process.cwd() + "/pipeline/search/competitor-research.ts");
const src = readFileSync(process.cwd() + "/pipeline/social/linkedin-research.ts", "utf8");
const cut = (from: string, to: string) => { const a = src.indexOf(from), b = src.indexOf(to, a); if (a < 0 || b < 0) throw new Error(`missing ${from}`); return src.slice(a, b); };
const code = [cut("export const clip", "const hid"), cut("const num", "async function call"), cut("function formatOf", "export type LiResult")].join("\n")
  .replace("export const clip", "const clip");
const js = transformSync(code, { loader: "ts" }).code;
const make = new Function("call", `${js}\nreturn { readPage, clip };`) as (c: unknown) => { readPage: (co: string, u: string, d: string) => Promise<any>; clip: (t: string, n: number) => string };
let items: unknown = [];
const L = make(async () => ({ ok: true, body: { output: { data: { items } } }, usd: 0.001 }));

const brand = [
  ["arcticwolf.com", [], ["arctic wolf login", "arcticwolf pricing", "wolf security", "arctic-wolf.com", "best mdr"]],
  ["sisa.com", [], ["sisa careers", "visa sisal", "sisa-labs", "SISA security"]],
  ["www.Expel.io", ["Expel Inc."], ["expel mdr", "expelled", "expel inc review", "expelinc"]],
  ["ab.com", ["Fernway Co"], ["ab testing", "fernway co pricing", "fernwayco", "fern way"]],
  ["fernway.com", ["", "AB"], ["fernway close", "fern-way", "abc"]],
] as const;
const out: any = { brand: brand.map(([d, extra, ks]) => ({ domain: d, extra, out: ks.map((k) => [k, R.brandTest(d, [...extra])(k)]) })), pages: [], clip: [] };
const pages: unknown[][] = [
  [],
  [{ text: "Hello", shareUrl: "https://li/1", createdUtc: 1700000000, engagement: { likes: 10, comments: "2", shares: "1,200" }, author: { followers: "12,345 followers" }, postImages: ["x"] },
   { text: 42, url: "https://li/2", createdUtc: "1699000000", postVideo: { a: 1 }, engagement: { likes: null } },
   { text: "𝐟𝐚𝐧𝐜𝐲 😀".repeat(80), contentAttributes: [{ type: "DOCUMENT" }], createdUtc: 1698000000.5 },
   { contentAttributes: { kind: "Poll" }, engagement: { likes: 3.5, comments: 1, shares: 0 } }],
  [{ text: "only", createdUtc: 1700000000, engagement: { likes: 0, comments: 0, shares: 0 }, author: { followers: 0 } }],
  [{ text: "a", createdUtc: 1700000000, author: { followers: 500 } }, { text: "b", createdUtc: 1700000000 }],
];
for (const p of pages) { items = p; out.pages.push({ items: p, out: await L.readPage("co", "https://www.linkedin.com/company/x", "2026-12-18") }); }
for (const t of ["abc", "𝐟𝐚𝐧𝐜𝐲", "😀😀😀"]) out.clip.push({ in: t, n: 2, out: L.clip(t, 2) });
writeFileSync(process.argv[2]!, JSON.stringify(out, null, 1));
