// Node's Search changes since the open-source copy, on fixed inputs, for crates/areas/tests/search_drift_vectors.rs:
// hub pages left out of the targets, linking-site summaries, "Which GTM do you mean?", Google's shared top 10 in
// keyword grouping, the published pages check, accent-folded brand matching and the searches an AI ran, repeated
// text in a draft. No network, no database.
// Usage, from the Node app root (.pa-ref): tsx <this> <out.json>
import { writeFileSync } from "node:fs";
const R = process.cwd();
const SERP = await import(R + "/pipeline/search/serp.ts");
const M = await import(R + "/pipeline/search/meaning.ts");
const KG = await import(R + "/lib/keyword-groups.ts");
const PC = await import(R + "/pipeline/search/page-check.ts");
const T = await import(R + "/pipeline/search/tracking.ts");
const H = await import(R + "/lib/humanize.ts");
const P = await import(R + "/pipeline/search/prompts.ts");

const hubs = ["https://acme.io/", "https://acme.io/en-gb/", "https://acme.io/blog", "https://acme.io/blog/", "https://acme.io/blog/my-post",
  "https://acme.io/blog/category/sales", "https://acme.io/tags/x/", "https://acme.io/news/page/2", "https://acme.io/resources", "https://acme.io/Guides",
  "not a url", "https://acme.io/de", "https://acme.io/product/tags", "https://acme.io/collections/summer"];
const links = [{ output: { summary: { referringDomains: 1234, domainRank: 57.6 } } }, { result: { data: { referring_domains: "88", domain_rank: "130" } } },
  { output: { authority: 12 } }, { output: {} }, null, { summary: { refdomains: 9 } }, { output: { referring_domains: 10, summary: { sersptatDomainRank: -4 } } }];
const gtmHits = [
  { title: "How Google Tag Manager works", snippet: "Google Tag Manager (GTM) lets you add tags." },
  { title: "What is GTM? Google Tag Manager explained", snippet: "GTM, or Google Tag Manager, is free." },
  { title: "GTM guide", snippet: "Set up Google Tag Manager in minutes." },
  { title: "Go-to-market basics", snippet: "A GTM strategy is your go-to-market plan." },
  { title: "Tag manager tips", snippet: "Use GTM with care." },
];
const meanings = [
  { keyword: "how gtm works", hits: gtmHits, about: "Fernway. We help B2B teams with go-to-market. GTM engineers for your go-to-market motion." },
  { keyword: "how gtm works", hits: gtmHits, about: "Fernway. We build Google Tag Manager setups." },
  { keyword: "how gtm works", hits: gtmHits, about: "" },
  { keyword: "how gtm works", hits: gtmHits.slice(0, 2), about: "go-to-market" },
  { keyword: "crm for law firms", hits: gtmHits, about: "Customer Relationship Management for lawyers" },
  { keyword: "best seo tools", hits: [{ title: "Search Engine Optimization tools" }, { title: "SEO: Search Engine Optimization" }, { title: "Top SEO picks", snippet: "search engine optimization (SEO) software" }], about: "Sales Enablement Ops (SEO) for teams" },
];
const exps = [["gtm", "Google Tag Manager and go-to-market, plus good time management."], ["crm", "a CRM (customer relationship management) tool"], ["abm", "Account-Based Marketing — account based marketing"], ["x", "x"]];
const t10 = (n: number, from = 0) => Array.from({ length: n }, (_, i) => `https://www.site${i + from}.com/page/?q=1`);
const kws = [
  { keyword: "contract management software", volume: 900, serp: t10(10) },
  { keyword: "contract lifecycle management", volume: 700, serp: t10(10, 1) },
  { keyword: "contract tracking tool", volume: 500, serp: t10(10, 8) },
  { keyword: "contract management tools", volume: 400, serp: t10(10, 20) },
  { keyword: "msp pricing", volume: 300 },
  { keyword: "managed it service provider pricing", volume: 200 },
  { keyword: "corporate finance software", volume: 150 },
  { keyword: "corporate financing software", volume: 140 },
  { keyword: "network operations center", volume: 120, serp: t10(4) },
  { keyword: "noc", volume: 110, serp: t10(10) },
];
const at = "2026-12-22T10:00:00.000Z";
const html = (o: { title?: string; desc?: string; canon?: string; robots?: string; h1?: string[]; ld?: string[]; words?: number }) =>
  `<html><head>${o.title ? `<title>${o.title}</title>` : ""}${o.desc ? `<meta name="description" content="${o.desc}">` : ""}${o.canon ? `<link rel="canonical" href="${o.canon}">` : ""}${o.robots ? `<meta name="robots" content="${o.robots}">` : ""}${(o.ld ?? []).map((t) => `<script type="application/ld+json">{"@type":"${t}"}</script>`).join("")}</head><body>${(o.h1 ?? []).map((h) => `<h1>${h} <b>x</b>&nbsp;</h1>`).join("")}<p>${"word ".repeat(o.words ?? 10)}</p></body></html>`;
const url = "https://www.acme.io/guide/";
const looks = [
  PC.lookOf(html({ title: "Guide", desc: "A long description ".repeat(8), canon: url, h1: ["Guide"], ld: ["Article", "BreadcrumbList", "Article"], words: 600 }), 200, url, new Date(at)),
  PC.lookOf(html({ title: "Guide v2", canon: "https://acme.io/other", robots: "NOINDEX, follow", h1: ["A", "B"], ld: ["BreadcrumbList"], words: 100 }), 200, "https://acme.io/guide", new Date(at)),
  PC.lookOf("", 0, url, new Date(at)),
  PC.lookOf(html({ title: "Guide" }), 404, url, new Date(at)),
  PC.lookOf(html({ title: "Guide", canon: url, h1: ["Guide"], words: 50 }), 200, "https://acme.io/moved", new Date(at)),
];
const pairs: [number | null, number][] = [[null, 0], [null, 1], [0, 1], [0, 0], [0, 2], [0, 3], [null, 4], [0, 4], [1, 0]];
const brandMap = { "acme.com": "Café Acme", "larkfield.com": "Larkfield", "zoe.io": "Zoë" };
const brandTexts = ["Try Cafe Acme or see https://acme.com/blog and mail sales@larkfield.com.", "Zoe and Zoë and café acme", "LARKFIELD.COM is listed; larkfield ranks", "Nothing here"];
const bodies = [
  { searchQueries: ["best clm", "  x ", "contract software 2026"], other: { query: "nested q" } },
  { output: [{ type: "web_search_call", action: { query: "clm tools" } }, { content: [{ text: "hi" }] }], fan_out_queries: { "0": "a b c", text: "d e f" } },
  { queries: [{ text: "ignored? maybe" }, "plain one"] },
  "string body",
];
const blocks = [
  { id: "a", kind: "p", text: "Every contract gets one clear owner. Short one." },
  { id: "b", kind: "h2", text: "Every contract gets one clear owner." },
  { id: "c", kind: "p", text: "Renewals stay visible. Every contract gets one CLEAR owner! Short one." },
  { id: "d", kind: "list", text: "Renewals stay visible to the whole team.\nRenewals stay visible to the whole team." },
  { id: "e", kind: "faq", text: "Renewals stay visible to the whole team. Ok." },
];
const out = {
  hubs: hubs.map((u) => ({ in: u, out: SERP.isHubPage(u) })),
  links: links.map((b) => ({ in: b, out: SERP.parseLinks(b) })),
  shortForms: ["how gtm works", "Best CRM for SaaS (2026)", "abm vs seo", "a1 b22 ccccc dddddd"].map((k) => ({ in: k, out: M.shortForms(k) })),
  expansions: exps.map(([t, x]) => ({ term: t, text: x, out: M.expansions(t, x) })),
  meanings: meanings.map((m) => ({ ...m, out: M.detectMeaning(m.keyword, m.hits, m.about) })),
  shared: [[t10(10), t10(10, 3)], [t10(4), t10(10)], [t10(10), t10(10, 9)], [undefined, t10(10)]].map(([a, b]) => ({ a: a ?? [], b, out: KG.serpShared(a, b) })),
  shapes: ["msp pricing", "managed it service provider pricing", "corporate financing", "what is a noc"].map((k) => ({ in: k, out: KG.shapeOf(k) })),
  clusters: { in: kws, out: KG.clusterKeywords(kws.map((k) => ({ ...k, ranks: {}, urls: {} }))).map((c: any) => ({ main: c.main.keyword, related: c.related.map((r: any) => r.keyword) })) },
  looks,
  compare: pairs.map(([b, n]) => ({ base: b, now: n, out: PC.compare(b === null ? null : looks[b], looks[n], url) })),
  matchable: brandTexts.map((t) => ({ in: t, out: T.matchable(t) })),
  brands: { map: brandMap, cases: brandTexts.map((t) => ({ in: t, out: T.brandsInOrder(t, brandMap) })) },
  searches: bodies.map((b) => ({ in: b, out: T.searchesOf(b) })),
  repeated: { blocks, out: H.repeatedText(blocks as any), human: H.detectAi(blocks as any).human },
  outreach: [{ domain: "g2.com", brand: "Juro", page: "https://fernway.io/guide", company: "Fernway", site: "fernway.io" }, { domain: "g2.com", company: "Fernway", site: "fernway.io" }].map((i) => ({ in: i, out: P.outreachPrompt(i) })),
};
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
