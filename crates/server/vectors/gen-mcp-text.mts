// The app's text helpers for the customer's AI tools, on fixed inputs, for crates/server/src/api/mcp_tools/text.rs:
// markdownToBlocks (search-tools.ts), issueBlocks (gtm-tools.ts) and liveScore (lib/score.ts). Ids are left out (random).
// No network, no database. Usage, from the Node app root (.pa-ref): tsx <this> <out.json>
import { writeFileSync } from "node:fs";
const R = process.cwd();
process.env.DATABASE_URL ??= "postgres://nobody@127.0.0.1:1/none";
const S = await import(R + "/pipeline/engine/search-tools.ts");
const G = await import(R + "/pipeline/engine/gtm-tools.ts");
const L = await import(R + "/lib/score.ts");
const noIds = (bs: any[]) => bs.map(({ id: _id, ...b }) => b);

const md = [
  "# Title\n\n## Why it matters\nFirst line under it.\n\nSecond para\nwraps here.\n\n- one\n- two\n* three\n\n1. a\n2) b\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nQ: What?\nA: That.\n\n### Deep\n\n## Head only",
  "\r\nPlain text only.\r\n\r\n\r\n## H\n- x\n- y\n\nQ: no answer here",
  "",
  "## Heading\n## Another directly\n\n-not a list\n\n  - indented item\n  - next",
  "Ünïcode — dash’s line\n\n## Café “quotes”\n\n|only one row|",
];
const issues = [
  "## Hello\nBody under heading\n\n---\n\n[Read more](https://acme.com/x)\n\nPlain para\n\n[Not a button](ftp://x)\n\n#### Small\n\n-----",
  "\r\n\r\nJust text\n\n[Two](https://a.io) [links](https://b.io)",
];

const serp = (n: number, base: number) => Array.from({ length: n }, (_, i) => ({ pos: i + 1, url: `https://s${i}.com/p`, title: `T${i}`, readable: i !== 2, excluded: i === 4, mine: i === 5, words: base + i * 137, headings: 3 + (i % 5), score: 60 + i }));
const research = (n: number, base: number) => ({ serp: serp(n, base), terms: [{ term: "contract renewal", min: 2, max: 6 }, { term: "reminder", min: 3, max: 9 }, { term: "notice period", min: 1, max: 3 }, { term: "c++", min: 1, max: 2 }],
  headings: [], questions: [], wordRange: [0, 0], contentType: "Explainer" });
const body = "## Contract renewal reminders\n\nContract renewal reminders help you never miss a notice period. Reminders go out early.\n\n## How reminders work\n\nEach reminder lands before the notice period ends. Contract renewal is then easy.\n\n- one reminder\n- two reminders\n\n## Pricing\n\nPlain words here that are long enough to count as a paragraph for the structure check.";
const pages = [
  { keyword: "contract renewal reminders", research: research(8, 900), outline: { meta: "x".repeat(130) } },
  { keyword: "Contract Renewals Software", research: research(3, 400), outline: { meta: "short" } },
  { keyword: "notice period", research: research(0, 0), outline: null },
  { keyword: "c++ reminders", research: research(6, 1500) },
  { keyword: "nothing", research: null },
];
const scores = pages.flatMap((p) => [body, "## Only\n\nShort.", body.repeat(4)].map((m) => {
  const blocks = S.markdownToBlocks(m, `How ${p.keyword} works`);
  const s = L.liveScore({ ...p, outline: p.outline ?? undefined } as any, blocks, []);
  return { page: p, markdown: m, title: `How ${p.keyword} works`,
    score: s ? { total: s.total, seo: s.seo, words: s.words, headings: s.headings, paragraphs: s.paragraphs, images: s.images, ranges: s.ranges, terms: s.terms, keywordInTitle: s.keywordInTitle, keywordInHeadings: s.keywordInHeadings } : null };
}));

writeFileSync(process.argv[2]!, JSON.stringify({
  markdown: md.map((m) => ({ md: m, title: "T", blocks: noIds(S.markdownToBlocks(m, "T")) })),
  issues: [...md, ...issues].map((m) => ({ md: m, blocks: noIds(G.issueBlocks(m)) })),
  scores,
}, null, 1) + "\n");
process.exit(0);
