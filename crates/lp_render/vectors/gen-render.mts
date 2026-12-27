// Golden vectors for the landing-page renderer port (render/, tags.rs, layouts.rs, looks.rs, themes.rs, beacon.rs,
// seo.rs): Node renders of every template and design, every layout of every kind, every theme and look, the tag modes,
// several brands, documents and resolved pages, plus unit cases. tests/render_vectors.rs compares strings exactly.
// Run from .pa-ref (this file by absolute path) with an empty HOME; then put back the one OSS wording kept in Rust:
// "Written by your Claude when published" → "Written by your AI when published".
//   env -i PATH="$PATH" HOME="$PWD/../.dev/codex-home" node_modules/.bin/tsx <this> <out.json>
import { writeFileSync } from "node:fs";
const R = await import(process.cwd() + "/lib/lp-render.ts");
const P = await import(process.cwd() + "/lib/lp-render/page.ts");
const CSS = await import(process.cwd() + "/lib/lp-render/css.ts");
const H = await import(process.cwd() + "/lib/lp-render/helpers.ts");
const L = await import(process.cwd() + "/lib/lp.ts");
const D = await import(process.cwd() + "/lib/lp-designs.ts");
const LY = await import(process.cwd() + "/lib/lp-layouts.ts");
const LK = await import(process.cwd() + "/lib/lp-looks.ts");
const TH = await import(process.cwd() + "/lib/lp-themes.ts");
const T = await import(process.cwd() + "/lib/abm-lp-tags.ts");
const SEO = await import(process.cwd() + "/lib/lp-seo.ts");
const B = await import(process.cwd() + "/lib/lp-beacon.ts");
const out = process.argv[2]!;
const cases: any[] = [];
const add = (kind: string, args: any[], o: any) => cases.push({ kind, args, out: o });
const clone = (x: any) => JSON.parse(JSON.stringify(x));
const now = new Date(0);
let nid = 0;
const ids = (secs: any[]) => secs.map((s) => ({ ...s, id: `s${(nid++).toString(36)}` }));

const BRANDS: any[] = [
  { name: "Fernway", colors: ["#2563eb", "#f8fafc"], fonts: { head: "Inter", body: "Inter" } },
  { name: "Northwind Labs", logoUrl: "https://example.com/logo.png", colors: ["#ffffff", "#0f766e", "#e5e7eb"], fonts: { head: "Poppins", body: "Lato" } },
  { name: "Acme & Co <b>", logoUrl: "https://cdn.example.com/a.svg", logoDarkUrl: "https://cdn.example.com/a-dark.svg", colors: ["#e11d48"], fonts: { head: "Bad;Font", body: "Source Sans 3" } },
  { name: "", colors: [], fonts: { head: "Inter", body: "Inter" } },
  { name: "Sunny Day", colors: ["#FACC15", "#111827"], fonts: { head: "DM Sans", body: "Fraunces" } },
];
const SEED = { you: "Fernway", offer: "Contract management", buyer: "Legal ops leads", proofTitle: "Globex cut review time by 60%", proofBody: "Before: email chains. After: one place.", proofMetric: "60%", customers: ["Globex", "Initech", "https://logo.example.com/umbrella.png", "Hooli", "Stark Industries"], competitor: "Ironclad" };
const SEED2 = { you: "Fernway", offer: "", buyer: "" };
const TAGS = { "company.name": "Globex", "company.industry": "logistics", "company.city": "Austin", "person.first_name": "Dana", "company.logo": "https://logo.example.com/globex.png" };
const ACCOUNT = { name: "Globex", domain: "globex.com", logo: "https://logo.example.com/globex.png" };
const VERSION = { id: "v1", name: "Logistics", color: "#0ea5e9", accent: "#16a34a", edition: "Logistics edition" };

// ---- templates and designs --------------------------------------------------------------------------------------------
const pages: { name: string; sections: any[]; parts: any; seo: any }[] = [];
for (const t of L.TEMPLATES) for (const [si, seed] of [SEED, SEED2].entries()) {
  const p = L.fromTemplate(t.key, seed, now);
  pages.push({ name: `tpl:${t.key}:${si}`, sections: p.sections, parts: p.parts, seo: p.seo });
}
for (const [i, d] of D.DESIGNS.entries()) {
  const p = D.fromDesign(d.key, i % 5 === 4 ? SEED2 : SEED, now, { brandColors: i % 3 === 1 });
  pages.push({ name: `design:${d.key}`, sections: p.sections, parts: p.parts ?? {}, seo: p.seo ?? { title: d.name, description: "" } });
}
pages.forEach((p, i) => add("render_lp", [p.sections, BRANDS[i % BRANDS.length], {}], R.renderLp(p.sections, BRANDS[i % BRANDS.length], {})));

// ---- every layout of every kind ---------------------------------------------------------------------------------------
const richest: Record<string, any> = {};
const size = (s: any) => JSON.stringify(s.f).length;
for (const p of pages) for (const s of p.sections) if (!richest[s.kind] || size(s) > size(richest[s.kind])) richest[s.kind] = s;
const ORDER = ["nav", "hero", "logos", "problem", "benefits", "steps", "case", "numbers", "quote", "compare", "speakers", "video", "asset", "takeaways", "form", "faq", "pricing", "calendar", "tour", "cta", "footer"];
const base = ORDER.filter((k) => richest[k]).map((k) => clone(richest[k]));
const IMGS = ["", "/lp-photos/s-team-laptops.webp", "https://img.example.com/hero.jpg", "/lp-photos/p-sarah-chen.webp"];
for (let n = 0; n < 10; n++) {
  const secs = ids(base.map((s, i) => {
    const x = clone(s); const ls = LY.LAYOUTS[x.kind] ?? []; delete x.layout;
    if (ls.length) x.layout = ls[n % ls.length].key;
    x.f.bg = LK.BGS[(i + n) % 4];
    if (x.kind === "hero") {
      x.f.look = LK.LOOKS[n % 6]; x.f.mock = LK.MOCKS[n % 9]; x.f.image = n % 3 === 2 ? IMGS[n % 4] : "";
      delete x.f.theme; delete x.f.colors;
      if (n % 2 === 1) { x.f.theme = TH.THEMES[(n * 3) % TH.THEMES.length].key; if (n % 4 === 3) x.f.colors = "brand"; }
    }
    return x;
  }));
  const o = n % 3 === 0 ? {} : n % 3 === 1 ? { editable: true, account: ACCOUNT } : { version: VERSION, showChanges: true, changed: [secs[2].id] };
  add("render_lp", [secs, BRANDS[n % BRANDS.length], o], R.renderLp(secs, BRANDS[n % BRANDS.length], o));
}
// Each hero layout with no picture, our photo, an outside picture; each theme on a small page.
const hero = richest.hero, logos = richest.logos, numbers = richest.numbers;
for (const [li, l] of (LY.LAYOUTS.hero ?? []).entries()) for (const [ii, img] of ["", "/lp-photos/s-office-loft.webp", "https://img.example.com/h.png"].entries()) {
  const h = clone(hero); h.layout = l.key; h.f.image = img; delete h.f.theme; delete h.f.colors; h.f.illo = ["factory", "bank", "office", ""][li % 4];
  if (ii === 1) h.f.mock = LK.MOCKS[li % 9];
  const secs = ids([h, clone(logos), clone(numbers)]);
  const o = ii === 2 ? { account: li % 2 ? ACCOUNT : { name: "Initech" }, editable: true } : {};
  add("render_lp", [secs, BRANDS[(li + ii) % BRANDS.length], o], R.renderLp(secs, BRANDS[(li + ii) % BRANDS.length], o));
}
for (const [ti, th] of TH.THEMES.entries()) {
  const h = clone(hero); h.f.theme = th.key; if (ti % 2) h.f.colors = "brand"; else delete h.f.colors; delete h.layout;
  const secs = ids([h, clone(numbers)]);
  const o = ti % 5 === 0 ? { version: VERSION } : {};
  add("render_lp", [secs, BRANDS[ti % BRANDS.length], o], R.renderLp(secs, BRANDS[ti % BRANDS.length], o));
}

// ---- tag modes, versions, accounts, hidden ----------------------------------------------------------------------------
{
  const p = pages.find((x) => x.name === "tpl:one:0")!;
  const secs = clone(p.sections);
  const h = secs.find((s: any) => s.kind === "hero");
  h.f.headline = "Hi {{company.name|there}}, {{person.title}} at {{company.city}} work";
  h.f.sub = "For {{company.industry|your industry}} teams like {{company.name}}.";
  secs[secs.length - 1].hidden = true;
  const parts = { ...p.parts, [`${h.id}.headline`]: { fallback: "Built for {{company.industry|teams}}" } };
  for (const tagMode of ["fill", "chips", "highlight"]) for (const tags of [TAGS, null]) {
    const o = { tags, tagMode, parts, ai: [`${h.id}.sub`], editable: tagMode === "chips" };
    add("render_lp", [secs, BRANDS[0], o], R.renderLp(secs, BRANDS[0], o));
  }
  for (const o of [{ showHidden: true }, { version: VERSION, account: ACCOUNT }, { version: { id: "v2", name: "x", color: "bad" } }, { form: { action: "/f/1", hidden: { a: "acc 1", v: "<v>" }, disabled: true } }, { form: { action: "/f/1", sent: true } }]) {
    add("render_lp", [secs, BRANDS[1], o], R.renderLp(secs, BRANDS[1], o));
  }
  const ebook = pages.find((x) => x.name === "tpl:report:0")!;
  const es = clone(ebook.sections); const a = es.find((s: any) => s.kind === "asset"); if (a) { a.f._read = "https://read.example.com/r/1"; a.f._pdf = "https://read.example.com/r/1.pdf"; a.f._ed = "Q3 edition"; }
  add("render_lp", [es, BRANDS[2], { form: { action: "#", sent: true } }], R.renderLp(es, BRANDS[2], { form: { action: "#", sent: true } }));
}

// ---- documents and resolved pages -------------------------------------------------------------------------------------
{
  const p = pages.find((x) => x.name === "tpl:demo:0")!;
  const docs: any[] = [
    { title: "Demo · {{company.name}}", description: "A \"quoted\" <page>" },
    { title: "T", noindex: true, canonical: "https://go.fernway.com/demo", tagSrc: "https://t.example.com/t.js", previewBar: "Preview: Logistics" },
    { title: "T", head: "<meta name=\"x\" content=\"y\">", beacon: { url: "https://app.example.com/b", pageId: "p1", versionId: "v1", holdout: true, wouldBe: "v2", account: "a1" }, recognize: { url: "https://app.example.com/r?p=1", after: 7.6 } },
    { title: "T", beacon: { url: "/b", pageId: "p1", versionId: "base" }, recognize: { url: "/r", after: 0.4 } },
  ];
  docs.forEach((o, i) => add("render_document", [p.sections, BRANDS[i % BRANDS.length], o], R.renderDocument(p.sections, BRANDS[i % BRANDS.length], o)));
  const faqPage = pages.find((x) => x.sections.some((s) => s.kind === "faq"))!;
  const page = { id: "p1", sections: faqPage.sections, parts: faqPage.parts, seo: { title: "{{company.name|Teams}} close faster", description: "For {{company.industry|every}} team" } };
  const base = { versionId: "base", kind: "base", why: "", holdout: false, version: null, audienceId: "", sections: faqPage.sections, changed: [], hidden: [], tags: null };
  const company = { ...base, versionId: "c1", kind: "company", accountId: "a1", account: { name: "Globex", domain: "globex.com", tags: TAGS }, version: VERSION, tags: TAGS };
  const audience = { ...base, versionId: "v1", kind: "audience", version: VERSION, tags: TAGS };
  const web = { url: "https://go.fernway.com/demo", site: { host: "go.fernway.com", prefix: "" }, image: { url: "https://cdn.example.com/og.png", width: 1200, height: 630, alt: "Demo" }, updatedAt: "2026-11-02T10:00:00.000Z" };
  const web2 = { url: "https://www.fernway.com/resources/demo", site: { host: "www.fernway.com", prefix: "/resources" }, image: null };
  const web3 = { url: "https://lp.example.com/fernway/demo", site: null };
  const os: [any, any][] = [
    [base, { form: { action: "/f" } }],
    [base, { form: { action: "/f" }, web, beacon: { url: "/b", pageId: "p1", versionId: "base" }, recognize: { url: "/r", after: 5 } }],
    [base, { form: { action: "/f" }, web: web2, canonical: "https://x.example.com/c" }],
    [base, { form: { action: "/f" }, web: web3, highlight: true, ai: [] }],
    [{ ...base, sections: faqPage.sections }, { form: { action: "/f" }, web: { ...web, site: web.site }, previewBar: "Preview" }],
    [company, { form: { action: "/f", hidden: { a: "a1" } }, web, recognize: { url: "/r", after: 5 } }],
    [audience, { form: { action: "/f" }, web: web2, highlight: true, ai: [`${faqPage.sections[1]?.id}.headline`] }],
    [{ ...base, page: 1 }, { form: { action: "/f" }, web: { ...web }, tagSrc: "https://t.example.com/t.js" }],
  ];
  const pg2 = { ...page, seo: { ...page.seo, google: false } };
  os.forEach(([r, o], i) => { const pg = i === 7 ? pg2 : page; add("page_document", [pg, r, BRANDS[i % BRANDS.length], o], R.pageDocument(pg, r, BRANDS[i % BRANDS.length], o)); });
}

// ---- css, looks, themes, pictures --------------------------------------------------------------------------------------
add("lp_css_all", [BRANDS[1], "#0f766e", "slate:brand"], CSS.lpCss(BRANDS[1], "#0f766e", "all", "slate:brand"));
add("lp_css_all", [BRANDS[0], "#2563eb", null], CSS.lpCss(BRANDS[0], "#2563eb", "all"));
add("lp_css", [BRANDS[2], null, ["hero:center", "logos:grid", "nothing:here"]], CSS.lpCss(BRANDS[2], undefined, ["hero:center", "logos:grid", "nothing:here"]));
for (const [b, serif, ital] of [[BRANDS[0], "", false], [BRANDS[1], "Instrument Serif", false], [BRANDS[4], "Fraunces", false], [BRANDS[2], "Fraunces", true], [BRANDS[1], "", true]] as const)
  add("font_href_of", [b, serif, ital], CSS.fontHrefOf(b, serif, ital));
for (const accent of ["#2563eb", "#facc15", "#0f172a"]) {
  for (const th of TH.THEMES) for (const brand of [false, true]) add("theme_css", [th.key, accent, brand], TH.themeCss(th, accent, brand, { tint: H.tint, onColor: H.onColor, readableOnWhite: H.readableOnWhite, contrast: H.contrast }));
  add("look_css", [null, accent, "Inter"], LK.lookCss("all", accent, "Inter", H.tint, H.readableOnDark(accent)));
  for (const keys of [["look:warm"], ["bg:dark", "bg:tint"], ["look:soft", "look:paper", "bg:soft"], []]) add("look_css", [keys, accent, "Inter"], LK.lookCss(keys, accent, "Inter", H.tint, H.readableOnDark(accent)));
}
for (const th of TH.THEMES) add("theme_phone_css", [th.key], TH.themePhoneCss(th));
add("mock_css", [null, "Poppins"], LK.mockCss("all", "Poppins"));
for (const ks of [["dashboard"], ["map", "chat", "map"], []]) add("mock_css", [ks, "Inter"], LK.mockCss(ks, "Inter"));
const MD = [
  { title: "Pipeline review", brand: "Fernway", host: "app.fernway.com", kpis: [], rows: [] },
  { title: "Q4 &amp; pipeline", brand: "<b>Acme</b>", host: "app.acme.com", kpis: [["$4.2M", "Pipeline"], ["18"], ["96%", "Win rate"], ["x", "y"]], rows: [["Globex renewal", "Due Jan 3", "Late", ""], ["Initech", "", "Signed", "ok"], ["Hooli"], ["Stark", "Owner set", "Review", "info"], ["A", "b", "c", "d"], ["E", "f", "Paid", ""], ["G", "h", "Overdue", ""]], account: "Globex" },
];
for (const k of LK.MOCKS) for (const [di, d] of MD.entries()) for (const dark of [false, true]) add("mock_html", [k, d, dark], LK.mockHtml(k, d, dark));
for (const [t, i] of [["Never miss a deadline", 0], ["Cut spend", 1], ["Plain words", 2], ["Plain words", 7], ["SOC 2 ready", 3], ["see everything", 4]] as const) add("icon_for", [t, i], LK.iconFor(t, i));
add("absolute_photos", ['<img src="/lp-photos/a.webp" srcset="/lp-photos/a-640.webp 640w, /lp-photos/a.webp 1200w">x/lp-photos/y', "https://app.example.com/"], LK.absolutePhotos('<img src="/lp-photos/a.webp" srcset="/lp-photos/a-640.webp 640w, /lp-photos/a.webp 1200w">x/lp-photos/y', "https://app.example.com/"));
for (const w of ["Sarah Chen · VP Ops", "Élise Brontë", "Lena Ortiz, CFO", "nobody"]) add("portrait_of", [w], LK.portraitOf(w));
for (const v of [" https://x.example.com/a.png ", "/lp-photos/s-lobby.webp", "/lp-photos/../x.webp", "http://x.com/a.png", ""]) add("pic", [v], LK.pic(v));

// ---- helpers -----------------------------------------------------------------------------------------------------------
for (const [a, b] of [["#2563eb", "#ffffff"], ["#facc15", "#0a0a0f"], ["#000000", "#ffffff"]]) add("contrast", [a, b], H.contrast(a, b));
for (const c of ["#2563eb", "#facc15", "#ffffff", "#7c3aed", "#0b0c18"]) {
  add("readable_on_white", [c], H.readableOnWhite(c)); add("readable_on_dark", [c], H.readableOnDark(c)); add("on_color", [c], H.onColor(c));
  for (const [k, to] of [[0.12, null], [0.8, "#000000"], [0.33, "#22d3ee"]] as const) add("tint", [c, k, to], to ? H.tint(c, k, to) : H.tint(c, k));
}
add("tint", ["bad", 0.5, null], H.tint("bad", 0.5));
for (const b of BRANDS) add("brand_accent", [b], H.brandAccent(b));
add("accent_of", [BRANDS[0], VERSION], H.accentOf(BRANDS[0], VERSION));
add("accent_of", [BRANDS[1], { id: "x", accent: "nope" }], H.accentOf(BRANDS[1], { id: "x", accent: "nope" }));
for (const s of [`a & b < "c" 'd'`, "\uE000x\uE002"]) add("esc", [s], H.esc(s));
for (const n of ["Sarah Chen", "  élan vital co ", "", "🙂 Smile Inc", "x"]) add("initials", [n], H.initials(n));
for (const n of ["Globex", "Initech", "", "Ünïcode 🙂"]) add("ink_of", [n], H.inkOf(n));

// ---- tags --------------------------------------------------------------------------------------------------------------
const TS = ["Hi {{company.name|there}}!", "{{ person.first_name }} at {{company.city}}, {{company.size}} .", "no tags", "{{company.name|a|b}} {{bad}} {{x.y|}}", ""];
for (const s of TS) {
  add("parse_tags", [s], T.parseTags(s));
  for (const vals of [TAGS, null, { "company.name": "  " }]) for (const hl of [false, true]) add("fill_tags", [s, vals, hl], T.fillTags(s, vals, { highlight: hl }));
}
for (const s of ["Hello {company}, in {industry} ({size}) — {you}", "{{company.name}} {company}", "x{company}}"]) add("migrate_text", [s], T.migrateText(s));
for (const a of [{ name: "Globex", domain: "globex.com", industry: "Logistics", size: 2400, place: "Austin, TX, United States", tags: { "research.trigger": "hiring" } }, { name: "Tiny" }, { name: "Mid", size: 150, place: "Berlin" }]) add("account_tags", [a], T.accountTags(a as any));
add("you_tags", ["Fernway", "Legal", [{ fact: "Cut review time 60%", type: "metric", topics: [], source: "" }, { fact: "SOC 2", type: "award", topics: [], source: "" }], [{ name: "Globex", industry: "Legal" }, { name: "Initech" }]], T.youTags("Fernway", "Legal", [{ fact: "Cut review time 60%", type: "metric", topics: [], source: "" }, { fact: "SOC 2", type: "award", topics: [], source: "" }], [{ name: "Globex", industry: "Legal" }, { name: "Initech" }]));
add("you_tags", ["Fernway", null, [], []], T.youTags("Fernway", undefined, [], []));
const fields = [{ id: "h.headline", label: "Headline", text: "Hi {{company.name}} in {{company.city|your city}}" }, { id: "h.sub", label: "Sub", text: "{{research.trigger}}" }];
const accts = [{ id: "a1", name: "Globex", tags: { "company.name": "Globex" } }, { id: "a2", name: "Initech" }];
add("tag_gaps", [fields, accts], T.tagGaps(fields, accts));

// ---- seo, beacon -------------------------------------------------------------------------------------------------------
for (const s of ["https://www.Acme.com/Resources/", "go.acme.com", "acme.com:8080/a/b/c", "acme.com/a/b/c/d", "localhost", "https://acme.com/a b", "acme.com./x?y=1#z"]) add("parse_site_address", [s], SEO.parseSiteAddress(s));
const SITES = [{ host: "go.acme.com", prefix: "" }, { host: "www.acme.com", prefix: "/resources" }, { host: "acme.com", prefix: "" }];
for (const s of SITES) {
  add("page_url", [s, "demo"], SEO.pageUrl(s, "demo")); add("robots_txt", [s], SEO.robotsTxt(s)); add("org_url", [s], SEO.orgUrl(s));
  for (const k of ["vercel", "netlify", "cloudflare", "nginx"]) add("proxy_snippet", [k, s, "app.example.com"], SEO.proxySnippet(k as any, s, "app.example.com"));
}
add("sitemap_xml", [[{ url: "https://a.com/x?a=1&b='2'" , lastmod: "2026-01-05T10:00:00.000Z" }, { url: "https://a.com/y", lastmod: "2026-02-03" }, { url: "https://a.com/z", lastmod: "nope" }, { url: "https://a.com/w" }]], SEO.sitemapXml([{ url: "https://a.com/x?a=1&b='2'", lastmod: "2026-01-05T10:00:00.000Z" }, { url: "https://a.com/y", lastmod: "2026-02-03" }, { url: "https://a.com/z", lastmod: "nope" }, { url: "https://a.com/w" }]));
add("sitemap_xml", [[]], SEO.sitemapXml([]));
for (const o of [{ google: undefined, onSite: true, personal: false }, { google: false, onSite: true, personal: false }, { onSite: true, personal: true }, { onSite: false, personal: false }, { onSite: true, personal: false, preview: true }]) add("shows_on_google", [o], SEO.showsOnGoogle(o as any));
const lds = [
  SEO.jsonLdFor({ url: "https://www.acme.com/resources/demo", title: "Demo {{company.name|}} <x>", description: "A & B", brand: { name: "Acme", logoUrl: "https://acme.com/l.png" }, site: SITES[1], image: "https://acme.com/og.png", updatedAt: "2026-03-04T05:06:07Z", faq: [{ q: "Q1?", a: "A1" }] }),
  SEO.jsonLdFor({ url: "https://go.acme.com/demo", title: "Demo", description: "", brand: { name: "" }, site: SITES[0] }),
  SEO.jsonLdFor({ url: "https://lp.example.com/x/demo", title: "Demo", description: "", brand: { name: "", logoUrl: "http://insecure" }, site: null }),
];
const ldIn = [
  { url: "https://www.acme.com/resources/demo", title: "Demo {{company.name|}} <x>", description: "A & B", brand: { name: "Acme", logoUrl: "https://acme.com/l.png" }, site: SITES[1], image: "https://acme.com/og.png", updatedAt: "2026-03-04T05:06:07Z", faq: [{ q: "Q1?", a: "A1" }] },
  { url: "https://go.acme.com/demo", title: "Demo", description: "", brand: { name: "" }, site: SITES[0] },
  { url: "https://lp.example.com/x/demo", title: "Demo", description: "", brand: { name: "", logoUrl: "http://insecure" }, site: null },
];
ldIn.forEach((x, i) => add("json_ld_for", [x], lds[i]));
const bad = [lds[0], { "@context": "http://schema.org", "@graph": [{ "@type": "WebPage", name: " ", url: "http://x", publisher: { "@id": "#nope" }, breadcrumb: { "@id": "#b" }, dateModified: "x" }, { name: "no type" }, { "@type": "FAQPage", mainEntity: [{ "@type": "Q", name: "", acceptedAnswer: {} }] }, { "@type": "BreadcrumbList", itemListElement: [{ "@type": "ListItem", position: 2, name: "", item: "x" }, { "@type": "X", position: 2, name: "n", item: "y" }] }, { "@type": "Organization", name: "", url: "x", logo: "y", "@id": 3 }, { "@type": "Thing" }] }, "str", { "@type": "FAQPage" }];
for (const d of bad) add("check_json_ld", [d], SEO.checkJsonLd(d));
for (const h of [
  { index: true, canonical: "https://a.com/x", title: "T \"q\"", description: "D", siteName: "Acme", url: "https://a.com/x", image: { url: "https://a.com/og.png", width: 1200, height: 630 }, jsonLd: lds[0] },
  { index: false, title: "", description: "", image: { url: "https://a.com/og.png" } },
  { index: false, title: "T", description: "", image: null, jsonLd: null },
]) add("seo_head", [h], SEO.seoHead(h as any));
add("faq_pairs", [pages.flatMap((p) => p.sections)], SEO.faqPairs(pages.flatMap((p) => p.sections)));
for (const b of [{ url: "https://app.example.com/b", pageId: "p1", versionId: "v1" }, { url: "/b", pageId: "p\"1", versionId: "v1", holdout: true, wouldBe: "v2", account: "a<1>" }]) add("beacon_script", [b], B.beaconScript(b));
for (const r of [{ url: "/r", after: 0.4 }, { url: "https://x.com/r?a=1", after: 7.5 }, { url: "/r", after: 99 }]) add("recognize_script", [r], P.recognizeScript(r));

writeFileSync(out, JSON.stringify({ year: new Date().getFullYear(), cases }));
console.log(cases.length, "cases");
