// Node's competitor helpers on fixed inputs (diff.ts, ads.ts pure parts, people.ts pure parts), for
// crates/areas/tests/competitor_vectors.rs. Nothing here calls out: only pure functions are run.
import { writeFileSync } from "node:fs";
const D = await import(process.cwd() + "/pipeline/competitors/diff.ts");
const A = await import(process.cwd() + "/pipeline/competitors/ads.ts");
const P = await import(process.cwd() + "/pipeline/competitors/people.ts");

const homes = [
  "# Close your books 3x faster\nThe close software for finance teams that hate spreadsheets.\n[Start free trial](https://x.com/signup)\n",
  "Skip to content\n![logo](x.png)\n## Welcome to Acme — the platform for **modern** teams\nWe use cookies to improve your experience.\nAcme helps you ship faster, with fewer bugs, since 2019.\n[Book a demo](/demo) [Log in](/login)",
  "",
  "# Close your books 3× faster\nThe close software for finance teams that hate spreadsheets!\n[Get started](https://x.com/signup)",
  "# Brand new: AI close agents\nAutomate reconciliations end to end. Updated December 12, 2026.\n[Talk to sales](/sales)",
  "<h1>Html heading</h1>\n# Real heading here\nsub line that is long enough to count as a subhead for sure\n",
];
const pricings = [
  "# Pricing\n## Starter\n$49 /month\n- 3 users\n- Basic reports\n## Pro\n$99 /month\n- 10 users\n- Advanced reports\n- API access\n## Enterprise\nContact sales\n- SSO\n",
  "# Pricing\n## Starter\n$59 /month\n- 3 users\n- Basic reports\n## Pro\n$99 /month\n- 10 users\n- Advanced reports\n## Scale\n$299/mo\n- Unlimited\n",
  "Plans start at €29 per user per month, billed yearly. Free for 14 days.",
  "",
  "| Plan | Price |\n|---|---|\n| Basic | $10 |\n| Team | $25/user/mo |",
];
const sitemaps = [
  `<?xml version="1.0"?><urlset><url><loc>https://acme.com/</loc></url><url><loc> https://www.acme.com/blog/post-1?utm=x </loc></url><url><loc><![CDATA[https://acme.com/pricing/]]></loc></url><url><loc>https://acme.com/a&amp;b</loc></url></urlset>`,
  `<sitemapindex><sitemap><loc>https://acme.com/sitemap-1.xml</loc></sitemap><sitemap><loc>https://acme.com/sitemap-2.xml.gz</loc></sitemap></sitemapindex>`,
  "not xml",
];
const urlSets = [
  ["acme.com/", "acme.com/blog/a", "acme.com/blog/b", "acme.com/pricing"],
  ["acme.com/", "acme.com/blog/a", "acme.com/blog/c", "acme.com/vs/rival", "acme.com/integrations/slack", "acme.com/pricing", "acme.com/customers/big-co", "acme.com/alternatives/rival", "acme.com/templates/close-checklist", "acme.com/blog/d", "acme.com/blog/e", "acme.com/blog/f", "acme.com/blog/g", "acme.com/blog/h", "acme.com/blog/i", "acme.com/blog/j"],
  [],
];
const paths = ["/vs/rival", "/compare/acme-vs-rival", "/alternatives/rival", "/integrations/slack", "/blog/how-to-close", "/customers/acme", "/templates/x", "/", "/pricing", "/solutions/finance-teams", "/glossary/accrual", "/use-cases/ap"];
const lnk = [
  ["linkedin", "linkedin.com/company/asana"], ["linkedin", "https://www.linkedin.com/company/1234567/"], ["linkedin", "https://www.linkedin.com/showcase/acme-labs"],
  ["linkedin", "https://www.linkedin.com/ad-library/search?companyIds=987"], ["linkedin", "https://www.linkedin.com/ad-library/search?accountOwner=Acme%20Inc"], ["linkedin", "https://x.com/company/a"],
  ["linkedin_page", "https://www.linkedin.com/ad-library/search?companyIds=987"], ["linkedin", "https://uk.linkedin.com/company/acme_co-uk"],
  ["google", "https://adstransparency.google.com/advertiser/AR123abc?region=US"], ["google", "https://adstransparency.google.com/?region=US&domain=www.acme.com"],
  ["google", "https://adstransparency.google.com/#?domain=acme.io"], ["google", "https://adstransparency.google.com/"], ["google", "https://google.com/advertiser/AR1"],
  ["meta", "https://www.facebook.com/ads/library/?active_status=all&view_all_page_id=55555"], ["meta", "https://www.facebook.com/profile.php?id=4242"],
  ["meta", "https://www.facebook.com/people/Acme-Co/100064/"], ["meta", "https://www.facebook.com/ads/library/?q=acme%20inc"], ["meta", "facebook.com/acmeco"],
  ["meta", "https://www.facebook.com/groups/abc"], ["meta", "https://fb.com/acme.page?ref=x"], ["meta", "https://instagram.com/acme"], ["meta", "not a link at all"],
];
const libs = [
  ["linkedin", { name: "Acme Inc" }, "acme.com"], ["linkedin", {}, "acme.co.uk"], ["google", { id: "AR123" }, "acme.com"], ["google", {}, "acme.com"],
  ["meta", { id: "555" }, "acme.com"], ["meta", { name: "Acme & Co" }, "acme.com"], ["meta", {}, "acme.com"], ["tiktok", {}, "acme.com"], ["tiktok", { name: "acme official" }, "acme.com"],
];
const bodies: [string, any][] = [
  ["linkedin", { totalAds: 42, ads: [{ id: 1, advertiser: "  Acme\n Inc ", headline: "Close faster", description: "Body   text", image: "https://i/1.png", url: "https://li/ad/1", adType: "Single Image", advertiserId: 77, advertiserUrl: "https://linkedin.com/company/acme", clickUrl: "https://acme.com/lp?utm=1", ctaText: "Learn more" }, { url: "https://li/ad/2", poster: "Acme", carouselImages: ["https://i/c.png"] }, { headline: "no id" }] }],
  ["linkedin", { ads: [] }],
  ["google", { number_of_ads_estimate: "120", ads: [{ creativeId: "CR1", advertiserName: "Acme", advertiserId: "AR9", imageUrl: "https://g/1.png", adUrl: "https://g/ad/1", format: "IMAGE", firstShown: "2026-03-01" }, { adUrl: "https://g/ad/2", format: "TEXT" }] }],
  ["meta", { searchResultsCount: 0, results: [{ ad_archive_id: "A1", page_name: "Acme", page_id: "P9", url: "https://fb/ad/1", start_date_string: "2026-05-02T07:00:00.000Z", snapshot: { title: "Big title", body: { text: "Hello" }, cards: [{ resized_image_url: "https://f/c.png", link_url: "https://acme.com/x" }], display_format: "IMAGE", page_profile_uri: "https://facebook.com/acme", page_profile_picture_url: "https://f/p.png", cta_text: "Sign Up" } }, { collation_id: 9, is_active: false }, { collation_id: 10, snapshot: { cards: [{ title: "Card title", body: "card body", cta_text: "Shop" }], page_name: "Acme Two" } }] }],
  ["tiktok", { handle: "acme", advertiser_data: { nickname: "Acme Official" }, brand_ads: [{ aweme_id: "T1", desc: "A  video", cover: "https://t/c.jpg", url: "https://tt/1" }, { url: "https://tt/2", thumbnail: "https://t/t.jpg" }] }],
  ["tiktok", {}],
  ["meta", { results: [] }],
];
const htmls = [
  `<a href="https://www.linkedin.com/company/acme-inc/">LinkedIn</a> <a href="https://www.facebook.com/sharer/sharer.php?u=x">share</a> <a href='https://facebook.com/acmeco/'>fb</a> <meta property="og:site_name" content="Acme Inc">`,
  `<a href="https://fb.com/plugins/like">x</a> <a href="https://m.facebook.com/acme.page?ref=1">x</a>`,
  `nothing here`,
  `<a href="https://uk.linkedin.com/company/acme_co%20x">x</a><meta property='og:site_name' content='A'>`,
];
const people = [
  `<a href="https://www.linkedin.com/in/jane-doe-1a2b3c4d/">Jane Doe</a> <a class="x" href="https://linkedin.com/in/bob-smith-42">  <span>LinkedIn</span> </a> https://www.linkedin.com/in/carol_ann-lee and https://uk.linkedin.com/in/dave%C3%A9-x`,
  `<a href="/in/x">x</a><a href="https://www.linkedin.com/in/mary-o'neil">Mary O'Neil Smith</a>`,
  ``,
];
const out = {
  homes: homes.map((h) => ({ in: h, out: D.parseHome(h) })),
  diffHome: homes.flatMap((a) => homes.map((b) => ({ a: a ? D.parseHome(a) : null, b: D.parseHome(b), out: D.diffHome(a ? D.parseHome(a) : null, D.parseHome(b)) }))),
  pricings: pricings.map((p) => ({ in: p, out: D.parsePricing(p) })),
  diffPricing: pricings.flatMap((a, i) => pricings.map((b) => ({ a: i === 3 ? null : D.parsePricing(a), b: D.parsePricing(b), out: D.diffPricing(i === 3 ? null : D.parsePricing(a), D.parsePricing(b)) }))),
  similar: [["Close your books faster", "Close your books 3x faster"], ["", ""], ["abc", "xyz"], ["The close software", "the close software!"]].map(([a, b]) => ({ a, b, out: D.similar(a!, b!) })),
  plain: ["**Bold** [link](https://x) ![img](y) `code` &amp; &nbsp; x", "  Spaces\n\nand\tTabs "].map((s) => ({ in: s, plain: D.plain(s), norm: D.norm(s) })),
  normUrl: ["https://www.Acme.com/Blog/Post/?utm=1#x", "http://acme.com", "acme.com/a", "https://acme.com/a%20b/", "not a url", "https://acme.com/%E0%A4%A"].map((u) => ({ in: u, out: D.normUrl(u) })),
  sitemaps: sitemaps.map((x) => ({ in: x, out: D.parseSitemap(x) })),
  diffPages: urlSets.flatMap((a, i) => urlSets.map((b) => ({ a: i === 2 ? null : a, b, out: D.diffPages(i === 2 ? null : a, b) }))),
  pricingFrom: urlSets.map((u) => ({ in: u, out: D.pricingFrom(u) })).concat([{ in: ["acme.com/plans", "acme.com/x"], out: D.pricingFrom(["acme.com/plans", "acme.com/x"]) }]),
  pricingLink: [["See [Pricing](/pricing) and [Docs](/docs)", "https://acme.com"], ["[Plans](https://acme.com/plans/)", "https://acme.com"], ["[Pricing](https://other.com/pricing)", "https://acme.com"], ["no links", "https://acme.com"]].map(([m, o]) => ({ md: m, origin: o, out: D.pricingLink(m!, o!) })),
  ideaOf: paths.map((p) => ({ in: p, out: D.ideaOf(p) })),
  sourceFromLink: lnk.map(([p, l]) => ({ p, link: l, out: A.sourceFromLink(p as any, l!) })),
  libraryLink: libs.map(([p, w, d]) => ({ p, w, domain: d, out: A.libraryLink(p as any, w as any, d as string) })),
  parse: bodies.map(([p, b]) => ({ p, body: b, out: A.parse(p as any, b) })),
  linksIn: htmls.map((h) => ({ in: h, out: A.linksIn(h) })),
  profilesIn: people.map((h) => ({ in: h, out: P.profilesIn(h) })),
  nameFromSlug: ["jane-doe-1a2b3c4d", "bob-smith-42", "carol_ann-lee", "dave%C3%A9-x", "x"].map((s) => ({ in: s, out: P.nameFromSlug(s) })),
  profileUrl: ["linkedin.com/in/jane/", "https://www.linkedin.com/in/jane-doe?x=1", "https://x.com/in/jane", ""].map((u) => ({ in: u, out: P.profileUrl(u) })),
};
writeFileSync(process.argv[2], JSON.stringify(out, null, 1));
