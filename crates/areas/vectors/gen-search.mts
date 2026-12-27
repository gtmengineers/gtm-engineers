// Node's Search helpers on fixed inputs, for crates/areas/tests/search_vectors.rs: AI readiness (robots.txt rules, HTML
// reading, llms.txt, the whole checklist and the drafts), the rank / AI answer parsers, the weekly plan, sitemaps,
// buying stages, suggestions and the Search Console window. No network, no database.
// Usage, from the Node app root (.pa-ref): tsx <this> <out.json> <this folder>/search-fixtures.json
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const R = process.cwd();
const FX = join(R, "pipeline/search/fixtures");
const fx = (n: string) => readFileSync(join(FX, n), "utf8");
// The answers the search tools give (track-*, serp-*, kw-*) are test inputs, not app behaviour: made-up companies in the
// shape of real responses, kept in search-fixtures.json next to this file (argv[3]) so the vectors and the Rust
// integration tests that serve them stay on the same made-up data. Anything not in it is read from the app.
const FIXED: Record<string, unknown> = process.argv[3] ? JSON.parse(readFileSync(process.argv[3], "utf8")) : {};
const fj = (n: string) => (n in FIXED ? structuredClone(FIXED[n]) : JSON.parse(fx(n)));
const L = await import(R + "/lib/readiness.ts");
const RS = await import(R + "/pipeline/search/readiness.ts");
const T = await import(R + "/pipeline/search/tracking.ts");
const W = await import(R + "/pipeline/search/weekly.ts");
const SM = await import(R + "/pipeline/search/sitemap.ts");
const ST = await import(R + "/lib/search-stage.ts");
const SG = await import(R + "/lib/suggest.ts");
const GW = await import(R + "/lib/gsc-window.ts");

// ---- readiness -------------------------------------------------------------------------------------------------------
const robots = [fx("readiness-robots.txt"), "User-agent: *\nDisallow: /a\nAllow: /a", "", "User-agent: *\nDisallow: /\n\nUser-agent: Googlebot\nAllow: /\n# c\nUser-agent: OAI-SearchBot\nDisallow: /private/*.pdf$\nSitemap: https://x.io/s.xml\nsitemap:https://x.io/t.xml",
  "Disallow: /early\nUser-agent: ClaudeBot\nUser-agent: GPTBot\nDisallow: /blog/\nAllow: /blog/open\nDisallow:\n"];
const bots = ["GPTBot", "CCBot", "OAI-SearchBot", "claude-searchbot", "Claude-SearchBot", "PerplexityBot", "Googlebot", "x", "ClaudeBot"];
const paths = ["/", "/pricing", "/admin/x", "/admin/public", "/admin/public/x", "/x?preview=1", "/blog/a", "/blog/public/a", "/a", "/private/a.pdf", "/private/a.pdfx", "/blog/open/1", "/early"];
const home = fx("readiness-home.html");
const htmls = [home, fx("readiness-spa.html"), home.replace("Organization", "Product"), "<html lang='fr-CA'><head><title>  A &amp; B\n</title><meta property=\"og:title\" content='X &quot;Y&quot;'><meta name=robots content=noindex><link href=\"/c\" rel=canonical></head><body><p>Hi &#233; there&nbsp;you</p><!-- gone --><svg><text>no</text></svg>don't stop—now</body></html>",
  "<script type=\"application/ld+json\"><![CDATA[{\"@type\":[\"Article\",\"FAQPage\"],\"sameAs\":\"https://x.com/a\",\"author\":{\"@type\":\"Person\",\"sameAs\":[\"https://github.com/a\"]}}]]></script><a href='https://www.linkedin.com/company/acme/'>x</a><a href=\"https://g2.com/products/acme?x\">g</a>"];
const llms = [fx("readiness-llms.txt"), "<!doctype html><html>", "Just text", "\uFEFF# Acme\n\n> What\n\n## Links\n- [a](https://other.io/a)\n- [b](/b)\n- [c](https://www.acme.io/c)", "# T\n## S\n"];
const page = (url: string, o: Record<string, unknown> = {}) => ({ url, status: 200, words: 300, title: "T", description: "D", types: ["Organization"], canonical: url, ...o });
const good = {
  site: "fernway.io", home: "https://www.fernway.io/",
  hosts: [{ from: "https://fernway.io/", to: "https://www.fernway.io/", status: 200, hops: 1 }, { from: "https://www.fernway.io/", to: "https://www.fernway.io/", status: 200, hops: 0 }, { from: "http://fernway.io/", to: "https://www.fernway.io/", status: 200, hops: 2 }],
  robots: { status: 200, text: fx("readiness-robots.txt") }, llms: { status: 200, text: fx("readiness-llms.txt") }, llmsFull: { status: 200, bytes: 900 },
  sitemap: { pages: 4, files: 1, inRobots: true, fromBing: 3, list: ["https://www.fernway.io/", "https://www.fernway.io/pricing", "https://www.fernway.io/product/contract-review", "https://www.fernway.io/blog/contract-review-checklist"] },
  pages: [page("https://www.fernway.io/", { ms: 61, ttfb: 42, kb: 154 }), page("https://www.fernway.io/pricing", { types: ["Product", "Offer"] }), page("https://www.fernway.io/product/contract-review", { words: 4, canonical: null, description: null }), page("https://www.fernway.io/blog/contract-review-checklist", { types: ["BlogPosting"], noindex: true })],
  homeHtml: { ogTitle: "F", ogImage: "https://www.fernway.io/og.png", ogDescription: null, twitterCard: null, lang: "en", sameAs: ["https://www.linkedin.com/company/fernway"], profiles: ["https://www.linkedin.com/company/fernway", "https://x.com/fernway"], xRobots: null },
  firewall: [{ bot: "OAI-SearchBot", status: 200 }, { bot: "Claude-SearchBot", status: 200 }, { bot: "PerplexityBot", status: 403 }],
};
const bad = {
  site: "acme.io", home: "https://acme.io/",
  hosts: [{ from: "https://acme.io/", to: "https://acme.io/", status: 200, hops: 0 }, { from: "https://www.acme.io/", to: "https://www.acme.io/", status: 200, hops: 0 }, { from: "http://acme.io/", to: "http://acme.io/", status: 200, hops: 0 }],
  robots: { status: 404, text: "" }, llms: { status: 200, text: "<!doctype html>" }, llmsFull: null,
  sitemap: { pages: 0, files: 0, inRobots: false, list: [] },
  pages: [page("https://acme.io/", { words: 3, title: null, description: null, types: [], canonical: "https://www.acme.io/", ms: 3100, ttfb: 1400, kb: 154 })],
  homeHtml: { ogTitle: null, ogImage: null, ogDescription: null, twitterCard: null, lang: null, sameAs: [], profiles: [], xRobots: "noindex" },
  firewall: [],
};
const dead = { site: "gone.io", home: null, hosts: [{ from: "https://gone.io/", to: null, status: 0, hops: 0 }, { from: "https://www.gone.io/", to: null, status: 0, hops: 0 }, { from: "http://gone.io/", to: null, status: 0, hops: 0 }], robots: null, llms: null, llmsFull: null, sitemap: { pages: 0, files: 0, inRobots: false }, pages: [], firewall: [] };
const midRaw = { ...good, robots: { status: 200, text: "User-agent: *\nDisallow: /\n" }, sitemap: { ...good.sitemap, inRobots: false, fromBing: undefined }, pages: good.pages.map((p) => ({ ...p, ms: undefined, ttfb: undefined, kb: undefined, words: 100 })), llms: { status: 200, text: "# x\n" } };
const raws = [good, bad, dead, midRaw];
const AT = "2026-11-13T10:00:00.000Z";
const graded = raws.map((r) => L.grade(r as any, AT));
const brands = [{ company: "Fernway", site: "fernway.io", pitch: "Contract software", offerings: ["Contract review", "E-sign"] }, { company: "Acme", site: "acme.io" }];
const skelPages = [{ url: "https://www.fernway.io/", title: null }, { url: "https://www.fernway.io/pricing", title: " Pricing " }, { url: "https://www.fernway.io/blog/contract-review_checklist", title: null }, { url: "https://www.fernway.io/blog/sign%20fast/", title: "" }, { url: "https://www.fernway.io/product-tours/a-b", title: "Tours" }];
const readiness = {
  robots: robots.map((t) => ({ text: t, groups: L.parseRobots(t), sitemaps: L.robotsSitemapLines(t), allowed: bots.map((b) => paths.map((p) => L.allowed(L.parseRobots(t), b, p))) })),
  bots, paths,
  html: htmls.map((h) => ({ html: h, visible: L.visibleText(h), words: L.wordCount(L.visibleText(h)), title: L.titleOf(h), description: L.meta(h, "description"), og: L.meta(h, "og:title"), robots: L.meta(h, "ROBOTS"), canonical: L.canonicalOf(h), lang: L.langOf(h), ld: L.jsonLdTypes(h), profiles: L.profileLinks(h) })),
  llms: llms.map((t) => ({ text: t, host: "acme.io", out: L.gradeLlms(t, "acme.io") })),
  secs: [0, 3, 9.99, 10, 42, 999, 1000, 1449, 3100, -5].map((ms) => ({ ms, out: L.secs(ms) })),
  at: AT,
  grade: raws.map((r, i) => ({ raw: r, out: graded[i] })),
  drafts: graded.map((g) => ({ robots: L.robotsDraft(g), robotsWith: L.robotsDraft(g, "https://x.io/sm.xml"), jsonld: brands.map((b) => L.jsonLdDraft(g, b)) })),
  skeleton: brands.map((b) => ({ brand: b, out: L.llmsSkeleton(b, skelPages) })), skelPages,
  prompt: brands.map((b) => L.llmsPrompt(b, "# skel\n")),
  clean: ["```markdown\n# A\n> b\n```", "Sure! Here it is:\n\n# Acme\n> x\n\nThanks", "  # Already\n", "no title"].map((t) => ({ in: t, out: L.cleanLlms(t) })),
  keyPages: [
    { home: "https://x.io/", urls: ["https://x.io/", "https://x.io/blog/a", "https://x.io/pricing", "https://x.io/about-us/team", "https://x.io/Pricing", "https://x.io/plans", "https://x.io/features", "https://x.io/z.pdf", "https://x.io/c"], html: "" },
    { home: "https://x.io/", urls: [], html: "<a href='/pricing'>p</a><a href=\"https://x.io/news/today\">n</a><a href='https://other.io/x'>o</a><a href='/a#b'>a</a><a href='/q'>q</a><a href='/r'>r</a><a href='/s'>s</a>" },
  ].map((c) => ({ ...c, out: RS.keyPages(c.home, c.urls, c.html) })),
};

// ---- tracking --------------------------------------------------------------------------------------------------------
const site = "fernway.io";
const brandMap = { "fernway.io": "Fernway", "larkfield.com": "Larkfield", "quill-sign.io": "Quillsign", "marrowell.co.uk": "Marrowell" };
const answers = ["Try Larkfield or fernway.io; LARKFIELD is cheaper.", "Quillsign (quill-sign) beats marrowell", "Fernwayish tools: none. Fern way?", "élan Larkfield", "", "We like Fernway—and Larkfield2 not."];
const tracking = {
  markets: [{ country: "United States" }, { country: "UK", language: "German" }, { country: " india ", language: "hi-IN" }, { country: "Brazil", language: "Portuguese-BR" }, { country: "fr", language: "fr", location: "Paris" }, "Germany", { country: "united arab emirates", language: "" }]
    .map((m) => ({ in: m, out: T.marketOf(m as any) })),
  hosts: ["www.Example.com/x", "https://sub.fernway.io/a", "fernway.io", "", "http://WWW.X.CO.UK:8080/a", "not a url at all"].map((u) => ({ in: u, out: T.hostOf(u), on: T.onSite(u, site) })),
  crawl20: T.parseCrawl4ai(fj("track-crawl4ai-20.json"), site), crawl100: T.parseCrawl4ai(fj("track-crawl4ai-100.json"), site),
  crawlFeatures: T.parseCrawl4ai({ results: [{ position: "2", url: "https://www.fernway.io/x" }, { position: 0, url: "https://a" }, { position: 3 }], blocks: ["organic", "ai_overview", "featured_snippet", "local_pack", "some_new_block", "related_searches"], ai_overview: { sources: [{ url: "https://blog.fernway.io/" }] }, featured_snippet: { url: "https://other.io" } }, site),
  crawlEmpty: T.parseCrawl4ai({ results: [], empty_reason: "google_no_results" }, site),
  anyapi: T.parseAnyapi(fj("track-anyapi.json")), dfs: T.parseDataforseo(fj("track-dataforseo.json")),
  chatgpt: T.parseChatgpt(fj("track-chatgpt.json")), gemini: T.parseGemini(fj("track-gemini.json")),
  aio: T.parseAiOverview(fj("track-aioverview.json"), site), aioOther: T.parseAiOverview(fj("track-aioverview.json"), "larkfield.com"),
  fixtures: Object.fromEntries(["track-crawl4ai-20.json", "track-crawl4ai-100.json", "track-anyapi.json", "track-dataforseo.json", "track-chatgpt.json", "track-gemini.json", "track-aioverview.json", "serp-cloro.json", "serp-page-larkfield.json", "serp-page-quillsign.json", "serp-page-tallowby.json", "serp-page-marrowell.json", "kw-keywords-info.json", "kw-related.json", "kw-autocomplete.json"].map((n) => [n, fj(n)])),
  brands: brandMap, brandOrder: answers.map((a) => ({ text: a, out: T.brandsInOrder(a, brandMap) })),
};

// ---- weekly plan -----------------------------------------------------------------------------------------------------
const docs = [
  { context: { site: "https://www.Fernway.io/", company: " Fernway ", country: "United Kingdom", language: "English" },
    pages: [{ keyword: "contract review", state: "planned", order: 2 }, { keyword: "Contract Review ", state: "published", order: 5 }, { keyword: "e-sign", state: "published", order: 1 }, { keyword: "skip", state: "proposed" }, { keyword: "stop", state: "stopped" }, { keyword: "", state: "planned" }, { keyword: "nda template", state: "draft" }],
    trackedKeywords: [{ keyword: "E-SIGN" }, { keyword: " clm software " }, {}],
    prompts: [{ id: "p1", text: " best clm? " }, { id: "", text: "x" }, { id: "p2", text: "   " }, { id: "p3", text: "nda tools" }],
    competitors: [{ domain: "larkfield.com" }, { domain: "https://www.quill-sign.io/x", on: true }, { domain: "off.io", on: false }, { domain: "fernway.io" }, { domain: "" }] },
  { context: { site: "" } }, { context: { site: "acme.io" } },
];
const weekly = {
  docs: docs.map((d) => ({ doc: d, out: W.planFrom("co_1", d as any) })),
  weeks: ["2026-11-16T00:00:00Z", "2026-11-22T23:59:59Z", "2026-11-23T08:00:00Z", "2027-01-01T12:00:00Z"].map((d) => ({ in: d, out: W.weekOf(new Date(d)) })),
  brandNames: ["pandadoc.com", "www.quill-sign.io", "https://x.co.uk/a", ""].map((d) => ({ in: d, out: W.brandName(d) })),
};

// ---- sitemaps, stages, suggestions, Search Console window --------------------------------------------------------
const sitemaps = [fx("sitemap-index.xml"), fx("sitemap-posts.xml"), fx("sitemap-urlset.xml"), "https://a.io/1\n  https://a.io/2 \nnot\nftp://x\r\nhttp://a.io/3", "<html>", ""].map((t) => ({ in: t, out: SM.parseSitemap(t) }));
const stages = ["what is clm", "best clm software", "clm pricing", "clm", "managed soc services", "n.o.c. monitoring", "contract review vs redlining", "hire a soc team"].flatMap((k) =>
  [["software", []], ["services", ["transactional"]], ["software", ["commercial"]]].map(([kind, intents]) => ({ k, kind, intents, out: ST.stageOf(k, intents as string[], kind as any) })));
const sellers = [["Managed SOC for banks", []], ["Contract software", ["CLM"]], ["", ["Penetration testing"]], ["We consult", []]].map(([p, o]) => ({ pitch: p, offerings: o, out: ST.sellerKind(p as string, o as string[]) }));
const inputs = [
  { company: "Fernway", site: "fernway.io", offerings: ["Contract review software", "E-sign"], buyers: "in-house legal teams", competitors: ["larkfield.com", "quill-sign.io"], queries: [{ key: "fernway login", clicks: 40, impressions: 100, position: 1 }, { key: "how to review a contract fast", clicks: 3, impressions: 900, position: 8.2 }, { key: "contract review checklist", clicks: 1, impressions: 400, position: 14 }],
    topics: ["Contract review", "NDAs"], icp: { titles: ["General Counsel"], industries: ["SaaS"], pains: ["slow contract turnaround"] }, rivalKeywords: [{ keyword: "clm software", domain: "larkfield.com", volume: 900 }, { keyword: "nda template", domain: "quill-sign.io", volume: 5000 }], existing: ["Best contract review software for small legal teams?"], year: 2026 },
  { company: "", site: "acme.io", offerings: [], buyers: "", competitors: [], queries: [], topics: [], icp: { titles: [], industries: [], pains: [] }, rivalKeywords: [], existing: [], year: 2026 },
];
const suggest = inputs.map((i) => ({ in: i, prompts: SG.suggestPrompts(i as any), starters: SG.keywordStarters(i as any) }));
const windows = [[28, "2026-11-13T10:00:00Z", null], [7, "2026-11-13T05:00:00Z", null], [91, "2026-03-09T09:30:00Z", "2026-03-01"], [28, "2026-11-13T10:00:00Z", "2026-12-01"]].map(([d, n, l]) => ({ days: d, now: n, last: l, out: GW.gscWindow(d as number, new Date(n as string), l as string | null) }));

writeFileSync(process.argv[2], JSON.stringify({ readiness, tracking, weekly, sitemaps, stages, sellers, suggest, windows }, null, 1));
