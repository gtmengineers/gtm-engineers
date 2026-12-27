// Node's competitor-structure helpers on fixed inputs, for crates/areas/tests/structure_vectors.rs.
import { writeFileSync } from "node:fs";
const S = await import(process.cwd() + "/pipeline/competitors/structure.ts");
const L = await import(process.cwd() + "/lib/structure.ts");
const empty = () => ({ pages: 0, home: 0, folders: {}, top: {}, topMore: 0, files: { read: 0, total: 0, capped: false, failed: 0 } } as any);

// countFile: a urlset, an index, plain text, other XML.
const urlset = `<?xml version="1.0"?><urlset xmlns="x">
<url><loc>https://acme.com/</loc></url>
<url><loc><![CDATA[https://acme.com/Integrations/Salesforce/]]></loc><lastmod>2023-04-05T10:00:00Z</lastmod></url>
<url><loc>https://acme.com/integrations/hubspot?x=1&amp;y=2</loc><lastmod>2021-01-02</lastmod></url>
<url><loc>https://acme.com/blog/2024/hello-world</loc><lastmod>bad</lastmod></url>
<url><loc>https://acme.com/blog/2023/older-post</loc></url>
<url><loc>https://acme.com/blog/news/a</loc></url>
<url><loc>https://acme.com/blog/2023/second</loc></url>
<url><loc>https://other.com/x/y</loc></url>
<url><loc>https://acme.com/files/report.pdf</loc></url>
<url><loc>https://acme.com/pricing</loc></url>
<url><loc>https://acme.com/caf%C3%A9/menu</loc></url>
<url><loc>https://acme.com/bad/%E0%A4%A</loc></url>
<url><loc>ftp://acme.com/x</loc></url>
<url><lastmod>2020-01-01</lastmod></url>
</urlset>`;
const index = `<sitemapindex><sitemap><loc> https://acme.com/s1.xml </loc></sitemap><sitemap><lastmod>x</lastmod><loc><![CDATA[https://acme.com/s2.xml.gz?a=1&amp;b=2]]></loc></sitemap><sitemap><loc>ftp://acme.com/s3</loc></sitemap></sitemapindex>`;
const plain = "https://acme.com/docs/start\r\nhttps://acme.com/docs/api/auth\nnot a url\nhttps://acme.com/docs/api/keys  \nhttps://other.com/docs/x\n https://acme.com/about \nhttps://acme.com/a b";
const files = [urlset, index, plain, `<?xml version="1.0"?><rss></rss>`, ""].map((t, i) => { const c = empty(); if (i === 0) c.slugs = []; const kids = S.countFile(c, t, "acme.com", i === 0); return { text: t, keepSlugs: i === 0, kids, counts: c }; });

// A big site for patterns and the tree.
const urls: [string, string | null][] = [];
for (let i = 0; i < 40; i++) urls.push([`https://acme.com/integrations/app-${i}`, `2022-0${(i % 9) + 1}-10`]);
for (let i = 0; i < 25; i++) urls.push([`https://acme.com/templates/${["sales", "legal", "hr", "ops"][i % 4]}/t-${i}`, null]);
for (let i = 0; i < 30; i++) urls.push([`https://acme.com/blog/post-${i}`, "2019-05-01"]);
for (let i = 0; i < 12; i++) urls.push([`https://acme.com/de/seite-${i}`, "2021-03-01"]);
for (let i = 0; i < 9; i++) urls.push([`https://acme.com/fr/page/${i}`, "2020-11-01"]);
for (let i = 0; i < 4; i++) urls.push([`https://acme.com/pt-br/p-${i}`, null]);
for (let i = 0; i < 3; i++) urls.push([`https://acme.com/en-us/p-${i}`, null]);
for (let i = 0; i < 22; i++) urls.push([`https://acme.com/vs/${i % 2 ? "rival" : "other"}-${i}`, "2024-02-02"]);
for (let i = 0; i < 6; i++) urls.push([`https://acme.com/archive/2023/x-${i}`, null], [`https://acme.com/archive/2024/x-${i}`, null], [`https://acme.com/archive/${2010 + i}/y`, null]);
for (let i = 0; i < 700; i++) urls.push([`https://acme.com/listings/item-${i}`, null]);
for (const p of ["pricing", "about", "careers", "contact", "security", "status"]) urls.push([`https://acme.com/${p}`, null]);
for (let i = 0; i < 14; i++) urls.push([`https://acme.com/solutions/s-${i}/x`, null]);
urls.push(["https://acme.com/", null]);
const big = empty(); big.slugs = [];
for (const [u, l] of urls) S.countOne(big, u, l, true);
big.files = { read: 3, total: 5, capped: true, failed: 1 };
const kw = (k: string | undefined, url: string, t: number, brand = false) => ({ k, url, t, brand });
const research = { traffic: 5000, keywords: [
  kw("salesforce integration", "https://acme.com/integrations/app-1", 400), kw("hubspot sync", "https://acme.com/integrations/app-2", 250.4), kw("acme", "https://acme.com/", 900, true),
  kw("acme login", "https://acme.com/login", 300), kw("acme vs rival", "https://acme.com/vs/rival-1", 120), kw("rival alternative", "https://acme.com/vs/rival-3", 80.6),
  kw("sales template", "https://acme.com/templates/sales/t-0", 60), kw("legal template", "https://acme.com/templates/legal/t-1", 55), kw(undefined, "https://acme.com/templates/hr/t-2", 10),
  kw("german", "https://acme.com/de/seite-1", 70), kw("french", "https://acme.com/fr/page/1", 20), kw("pricing", "https://acme.com/pricing", 140), kw("blog", "https://acme.com/blog/post-1", 3),
  kw("guides", "https://acme.com/guides/how/one", 90), kw("guides2", "https://acme.com/guides/two", 30), kw("listings", "https://acme.com/listings/item-4", 15),
  kw("salesforce integration", "https://acme.com/integrations/app-5", 30), kw("own kw", "https://acme.com/integrations/app-6", 500), kw("archive", "https://acme.com/archive/2023/x-1", 44),
  kw("weird", "acme.com/relative/path/x", 5), kw("rel", "/solutions/s-1/x", 7), kw("q", "https://acme.com/%E0%A4%A", 1),
] };
const outlines = { "/integrations/": { url: "https://acme.com/integrations/app-1", words: 450, links: 12, schema: ["SoftwareApplication"], linksTo: "3 /integrations/ pages", cta: "Get started (above the fold)", blocks: [{ tag: "H1", text: "Salesforce", note: "" }, { tag: "H2", text: "How it works", note: "3 steps" }] } };
const mineCounts = empty(); mineCounts.slugs = [];
for (const u of ["https://mine.com/", "https://mine.com/integrations/app-1", "https://mine.com/integrations/salesforce", "https://mine.com/blog/a", "https://mine.com/blog/b", "https://mine.com/pricing", "https://mine.com/de/x", "https://mine.com/listings/item-4", "https://mine.com/templates/sales/t-0", "https://mine.com/integrations/app-1"]) S.countOne(mineCounts, u, null, true);
mineCounts.gsc = [{ url: "https://mine.com/integrations/app-1", t: 30 }, { url: "https://mine.com/", t: 70.5 }, { url: "https://mine.com/pricing", t: 9 }];
const mineResearch = { traffic: null, keywords: [kw("own kw", "https://mine.com/integrations/app-1", 10)] };
const own = new Set(["own kw"]);
const builds: any[] = [];
const theirs = S.buildStructure({ domain: "acme.com", mine: false, period: "2026-12", at: "2026-12-01T00:00:00Z", counts: big, research, outlines, ownKeywords: own, takeaways: null, takeStatus: "writing" });
builds.push({ name: "big", in: { domain: "acme.com", mine: false, period: "2026-12", at: "2026-12-01T00:00:00Z", counts: big, research, outlines, ownKeywords: [...own], takeaways: null, takeStatus: "writing" }, out: theirs });
const mine = S.buildStructure({ domain: "mine.com", mine: true, period: "2026-12", at: "2026-12-02T00:00:00Z", counts: mineCounts, research: mineResearch });
builds.push({ name: "mine-gsc", in: { domain: "mine.com", mine: true, period: "2026-12", at: "2026-12-02T00:00:00Z", counts: mineCounts, research: mineResearch }, out: mine });
const noGsc = { ...mineCounts }; delete noGsc.gsc;
builds.push({ name: "mine-research", in: { domain: "mine.com", mine: true, period: "2026-12", at: "x", counts: noGsc, research: mineResearch }, out: S.buildStructure({ domain: "mine.com", mine: true, period: "2026-12", at: "x", counts: noGsc, research: mineResearch }) });
builds.push({ name: "research-only", in: { domain: "r.com", mine: false, period: "2026-11", at: "y", counts: empty(), research }, out: S.buildStructure({ domain: "r.com", mine: false, period: "2026-11", at: "y", counts: empty(), research }) });
builds.push({ name: "empty", in: { domain: "e.com", mine: false, period: "2026-11", at: "z", counts: empty(), research: null }, out: S.buildStructure({ domain: "e.com", mine: false, period: "2026-11", at: "z", counts: empty(), research: null }) });
const fileC = files[0]!.counts;
builds.push({ name: "small", in: { domain: "acme.com", mine: false, period: "2026-12", at: "a", counts: fileC, research: { traffic: 0, keywords: [kw("k", "https://acme.com/pricing", 3)] } }, out: S.buildStructure({ domain: "acme.com", mine: false, period: "2026-12", at: "a", counts: fileC, research: { traffic: 0, keywords: [kw("k", "https://acme.com/pricing", 3)] } }) });
// Language folders only from research.
const langR = { traffic: null, keywords: [kw("x", "https://l.com/de/a", 5), kw("y", "https://l.com/es/b/c", 6)] };
builds.push({ name: "lang-research", in: { domain: "l.com", mine: false, period: "2026-12", at: "b", counts: empty(), research: langR }, out: S.buildStructure({ domain: "l.com", mine: false, period: "2026-12", at: "b", counts: empty(), research: langR }) });

const places = ["https://acme.com/", "https://acme.com/Pricing/", "https://acme.com/a/b", "https://acme.com/a/b/c/d", "https://acme.com/de/x", "https://acme.com/en-us/x", "/rel/a", "rel", "https://acme.com/%E0%A4%A", "https://acme.com/caf%C3%A9/x", "not a url at all", ""].map((u) => ({ in: u, out: S.placeOf(u) }));
const kinds = ["/", "Other", "/{lang}/", "/de/", "/en-us/", "/integrations/", "/apps/", "/vs/", "/acme-vs-rival/", "/rival-alternatives/", "/templates/", "/glossary/", "/blog/", "/customers/", "/case-studies/", "/docs/", "/tools/", "/cities/", "/features/", "/pricing", "/about", "/PRICING/", ""].map((p) => ({ in: p, out: L.kindOf(p) }));
const shares = [[10, 100], [null, 100], [10, null], [10, 0], [0, 50]].map(([t, tot]) => ({ t, total: tot, out: L.shareOf(t as any, tot as any) }));

const html1 = `<html><head><script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"WebPage"},{"@type":["SoftwareApplication","Organization"]},{"@type":"https://schema.org/FAQPage"}]}</script>
<script type='application/ld+json'>[{"@type":"Product"},{"@type":"Product"}]</script><script type="application/ld+json">{bad json</script></head>
<body><nav><a href="/pricing">Pricing</a></nav><header>Top</header>
<h1>Salesforce   &amp; Acme integration</h1><p>Connect Salesforce to Acme in minutes and keep every contract in sync.</p>
<img src="a.png" alt="Screenshot of the &amp; sync"><a class="btn btn-primary" href="/signup">Get started →</a>
<table><caption>Plans</caption><tr><th>a</th></tr><tr><td>1</td></tr><tr><td>2</td></tr></table>
<h2>How it works</h2><ol><li>One</li><li>Two</li><li>Three</li></ol>
<h2>Features</h2><h3>Sync</h3><p>Two way sync of all records and fields.</p><h3>Alerts</h3><p>Know when something breaks in the flow.</p>
<h2>FAQ</h2><details><summary>Is it free?</summary>Yes</details><details><summary>Is it safe?</summary>Yes</details><h3>Does it scale?</h3>
<h2>Related</h2><a href="/integrations/hubspot">HubSpot</a><a href="/integrations/zoho/">Zoho</a><a href="/integrations">All</a><a href="https://other.com/x">x</a><a href="#top">top</a><a href="/integrations/salesforce">self</a>
<p>Short one</p><p>Ready to start your free trial today with us
<a href="/signup" class="cta">Get started</a><button>Book a demo</button>
<footer><a href="/terms">Terms</a></footer></body></html>`;
const html2 = `<body><header><a href="/x">Try it</a></header><main><h1>Main title</h1><h2>Only h2</h2><p>Some words here and there in the main.</p><a href="/blog/a">Read</a></main><footer>f</footer></body>`;
const html3 = `<div><p>No headings at all, just a paragraph of a few words.<p>Another paragraph that is also long enough.<!-- <h1>hidden</h1> --><svg><text>no</text></svg></div>`;
const html4 = `<h2>Questions?</h2><h3>What is it?</h3><h3>Who is it for?</h3><h3>How much?</h3><h2>Steps</h2><ul><li>a</li><li>b</li><li>c</li></ul><h2>Long read</h2><p>${"word ".repeat(260)}</p><h2>Empty</h2><h2>Table time</h2><table><tr><td>x</td></tr></table><h2>${"Very long heading ".repeat(8)}</h2><a href="/start">Start now for free</a>`;
const htmls = [[html1, "https://acme.com/integrations/salesforce"], [html2, "https://acme.com/a/"], [html3, "https://acme.com/"], [html4, "https://acme.com/faq"]].map(([h, u]) => ({ html: h, url: u, out: S.parseOutlineHtml(h!, u!, "acme.com"), schema: S.schemaTypes(h!) }));
const md1 = `# Salesforce + Acme **integration**

Connect [Salesforce](https://acme.com/integrations/salesforce) to Acme in minutes and keep every contract in sync.
![Screenshot](https://cdn.x/a.png) more text on this line here.

[Get started](https://acme.com/signup "title") [Docs](/docs/start)

## How it works
1. One
2) Two
- three

| a | b |
|---|:-:|
| 1 | 2 |
| 3 | 4 |
## FAQ
### Is it free?
### Is it safe?
### Does it scale?

## Pricing
Plans start at forty dollars a month for small teams.
[Book a demo](https://acme.com/demo)
| only | row |`;
const mds = [[md1, "https://acme.com/integrations/salesforce"], ["no structure here", "https://acme.com/"], ["", "https://acme.com/x"]].map(([m, u]) => ({ md: m, url: u, out: S.parseOutlineText(m!, u!, "acme.com") }));

const samples = S.samplesToRead(theirs, big);
const mineNoSlugs = mine;
const withYou = [L.withYou(theirs, mine), L.withYou(theirs, null), L.withYou(mine, mine)];
const prompts = [S.takeawayPrompt(L.withYou(theirs, mine), mineNoSlugs, "Fernway"), S.takeawayPrompt(theirs, null, "")];
const raws = [
  [{ text: " Integrations bring 13% ", section: "/integrations/", action: "plan" }, { text: "Lang", section: "/{lang}/…", action: "plan" }, { text: "Listings", section: "/listings/", action: "plan" },
   { text: "Prefix", section: "/integ", action: "none" }, { text: "Shape", section: "/vs/{competitor}", action: "skip" }, { text: "Sixth", section: "", action: "plan" }],
  [{ text: "Nothing", section: "/nowhere/", action: "plan" }, { text: "Two-letter", section: "/de/ pages", action: "plan" }, { text: "Root", section: "/", action: "plan" }],
];
const shaped = raws.map((r) => ({ raw: r, out: S.shapeTakeaways(r, theirs) }));
const out = { files, big: { urls, counts: big }, builds, patterns: S.detectPatterns(big), mineCounts, places, kinds, shares, htmls, mds, samples, withYou, prompts, shaped, theirs, mine,
  isLang: ["de", "pt-br", "en-us", "EN-GB", "zz", "de_DE", "deu", "zh-hant", "zh-hantx"].map((s) => ({ in: s, out: L.isLang(s) })) };
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
