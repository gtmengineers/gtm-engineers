// Node's website-read helpers on fixed inputs, for crates/areas/tests/site_read_vectors.rs. Run from the Node repo
// root (cwd). Most helpers aren't exported, so a copy of pipeline/site/read.ts with an export line added is written
// next to the output, imported, and removed.
import { readFileSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
const root = process.cwd();
const out = resolve(process.argv[2]!);
const src = readFileSync(join(root, "pipeline/site/read.ts"), "utf8")
  .replaceAll('from "@/', `from "${root}/`)
  .replaceAll('from "./store"', `from "${root}/pipeline/site/store"`)
  .replaceAll('from "./style"', `from "${root}/pipeline/site/style"`)
  .replaceAll('from "../', `from "${root}/pipeline/`);
const tmp = join(dirname(out), `read-export-${process.pid}.ts`);
writeFileSync(tmp, src + "\nexport { titleFrom, firstPage, listUrls, listCompetitors, applySell, fallbackSell };\n");
const R = await import(tmp);
rmSync(tmp);

const origin = "https://fernway.com";
const picks = [
  ["/pricing", "/Pricing/", "https://www.fernway.com/customers", "/blog", "/blog/post-1", "/privacy", "/de/preise", "/en-gb/x", "/logo.png", "https://other.com/a",
    "/a/b/c/d", "/a/b/c", "/about-us", "/solutions/close", "/integrations", "/very-long-path-name-for-nothing", "/x", "mailto:hi@fernway.com", "ftp://fernway.com/x", "/compare/rival",
    "/use-cases/ap", "/for-finance", "/security", "/feed", "http://fernway.com/plans", "/products", "/careers", "/team", "/contact", "/partners", "/news", "/docs"],
  ["https://fernway.com/", "/", "", "?q=1", "#top"],
  [],
];
const brands = [
  { brand: { title: "Fernway <b>Inc</b>", logos: [{ type: "logo", mode: "dark", url: "https://c/d.png" }, { type: "logo", url: "https://c/l.png" }, { type: "icon", url: "https://c/i.png" }], colors: ["#112233", { hex: "#abcdef" }, "red", "#1234567", { hex: 5 }, "#000000", "#FFFFFF", "#123123"] } },
  { output: { brand: { logos: [{ type: "icon", url: "https://c/i.png" }], colors: [] } } },
  { raw: { brand: { title: "", logos: [{ type: "logo", mode: "dark", url: "https://c/d.png" }] } } },
  { brand: { logos: [{ type: "logo", url: "javascript:x" }, { type: "logo", mode: "dark", url: "https://c/d.png" }] } },
  { brand: { logos: [{ type: "logo", url: "https://c/same.png" }, { type: "logo", mode: "dark", url: "https://c/same.png" }] } },
  null, {}, { brand: { logos: "x", colors: "y" } },
];
const comps = [
  { result: { data: [{ domain: "Rival.com", common: 12 }, { domain: "www.linkedin.com", common: 5 }, { domain: "fernway.com", common: 9 }, { domain: "closeco.io", relevance: "3" }, { domain: "", common: 1 }, { domain: "localhost" }, { domain: "g2.com" }, { domain: "docs.google.com" }, { domain: "x.io", common: "abc" }, { domain: "y.io", common: null }, { domain: "z.io", common: true }, null] } },
  { output: { result: { data: Array.from({ length: 20 }, (_, i) => ({ domain: `c${i}.com`, common: i })) } } },
  { data: "nope" }, null,
];
const sells: [any, any][] = [
  [{}, [{ company: "Fernway", pitch: "Close  software", offerings: [{ name: "Close Manager | AP Automation | Reports", line: "x" }, { name: "Solo", line: "<b>One</b> line" }, { name: "" }, "str", { name: "A" }, { name: "B" }, { name: "C" }], buyers: "Controllers", proof: ["Used by 400 teams", "", 5], tone: "Calm" }]],
  [{ company: "Kept" }, { company: "New", pitch: "", offerings: "no", proof: [] }],
  [{}, "just text"],
  [{}, [null, 3, { pitch: "From the second" }]],
  [{}, null],
];
const fallbacks: [any, { url: string; title: string }[], string][] = [
  [{}, [{ url: "https://fernway.com/", title: "Fernway | Close software" }, { url: "https://fernway.com/product/close", title: "Close – fast" }, { url: "https://fernway.com/features", title: "" }], "fernway.com"],
  [{ company: "", offerings: [] }, [], "acme.co.uk"],
  [{ company: "Set", offerings: [{ name: "X", line: "", url: "u" }] }, [{ url: "https://a.com/platform", title: "P" }], "a.com"],
];
const titles = [["# Hello *world* (beta)\nbody", "https://a.com/x"], ["## Hi\n", "https://a.com/y"], ["no heading", "https://a.com/"], ["", "https://a.com/use-cases/b2b-saas-crm.html"],
  ["", "https://a.com/why_fernway--now"], ["", "https://a.com/xyz-ai-hr"], ["#\n## ab\n# Real title here", "https://a.com/q"], ["text\r\n# Carriage\r\nmore", "https://a.com/c"], ["", "https://a.com/%C3%A9t%C3%A9-plan"]];
const firsts = [{ output: { pages: [{ markdown: "M", title: "T", metadata: { language: "en", ogImage: "https://i" } }] } }, { pages: [{ content: "C", metadata: { title: "MT", "og:image": "https://o" }, lang: "de" }] },
  { output: { text: "X", image: "https://p" } }, { output: "just a string" }, { output: { pages: [{ title: "no text" }] } }, null, {}, { output: { pages: [] }, pages: [{ raw_content: "R" }] }];
const lists = [{ output: { results: ["a", { url: "b" }, { link: "c" }, { loc: "d" }, 5, { x: 1 }] } }, { results: ["r"] }, { links: [{ url: "l" }] }, { output: { results: "no" } }, null];

const res = {
  pick: picks.map((urls) => ({ urls, out: R.pickPages(origin, "fernway.com", urls) })),
  brand: brands.map((b) => ({ in: b, out: R.parseBrand(b) })),
  comp: comps.map((b) => ({ in: b, out: R.listCompetitors(b, "fernway.com") })),
  sell: sells.map(([r, raw]) => { const r2 = structuredClone(r); R.applySell(r2, raw, "https://fernway.com/"); return { r, raw, out: r2 }; }),
  fallback: fallbacks.map(([r, pages, domain]) => { const r2 = structuredClone(r); R.fallbackSell(r2, pages, domain); return { r, pages, domain, out: r2 }; }),
  title: titles.map(([t, u]) => ({ text: t, url: u, out: R.titleFrom(t, u) })),
  first: firsts.map((b) => ({ in: b, out: R.firstPage(b) })),
  list: lists.map((b) => ({ in: b, out: R.listUrls(b) })),
};
writeFileSync(out, JSON.stringify(res, null, 1));
