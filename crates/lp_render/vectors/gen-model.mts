// Golden vectors for the landing-page model cluster (lp, lp-versions, lp-proof, lp-ebook, lp-ads, lp-results,
// lp-results-more, lp-designs, abm-ad). Each case is { f, a, o }: the Rust test calls the port of `f` with args `a`
// and compares with `o` (numbers within 1e-9 relative). Cases under "seq" share the section-id counter and run in order.
// Run from .pa-ref (this file by absolute path): env -i PATH="$PATH" HOME=… node_modules/.bin/tsx <this> <out.json>
import { writeFileSync } from "node:fs";
const NOW = Date.UTC(2026, 11, 18, 10, 30, 0);
const realNow = Date.now;
Date.now = () => NOW;
const L = await import(process.cwd() + "/lib/lp.ts");
const V = await import(process.cwd() + "/lib/lp-versions.ts");
const P = await import(process.cwd() + "/lib/lp-proof.ts");
const E = await import(process.cwd() + "/lib/lp-ebook.ts");
const A = await import(process.cwd() + "/lib/lp-ads.ts");
const R = await import(process.cwd() + "/lib/lp-results.ts");
const RM = await import(process.cwd() + "/lib/lp-results-more.ts");
const D = await import(process.cwd() + "/lib/lp-designs.ts");
const S = await import(process.cwd() + "/lib/lp-samples.ts");
const AD = await import(process.cwd() + "/lib/abm-ad.ts");

const norm = (x: unknown) => (x === undefined ? null : JSON.parse(JSON.stringify(x, (_k, v) => (Number.isNaN(v) ? "NaN" : v))));
const cases: { f: string; a: unknown[]; o: unknown }[] = [];
const seq: { f: string; a: unknown[]; o: unknown }[] = [];
const clone = <T,>(x: T): T => structuredClone(x);
const c = (f: string, a: unknown[], run: () => unknown) => { const args = norm(a); cases.push({ f, a: args, o: norm(run()) }); };

// ---- fixtures ---------------------------------------------------------------------------------------------------------------
const tags = (industries: string[], extra: Partial<Record<string, string[]>> = {}) => ({ industries, personas: [], sizes: [], stages: [], ...extra });
const lib: any[] = [
  { id: "p1", kind: "case", customer: "Acme Steel", domain: "acme.com", title: "Acme cut downtime 40%", stats: [{ value: "40%", label: "less downtime" }, { value: "3 weeks", label: "to go live" }], story: "Acme had five plants.\nThen it moved to one view.", quote: "It just works.", person: "Jane Roe", role: "COO", tags: tags(["Manufacturing"], { personas: ["COO"], sizes: ["201-1000"], stages: ["interested"] }), source: "https://acme.com/story", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p2", kind: "logo", customer: "Bluebank", title: "Bluebank", stats: [], logo: "https://cdn.bluebank.com/logo.png", tags: tags(["Banking"]), source: "https://bluebank.com", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p3", kind: "quote", customer: "Carex Health", title: "Carex quote", stats: [], quote: "Saved us hours every week.", person: "Dr. Lee", role: "CIO", tags: tags(["Healthcare"], { personas: ["CIO"] }), source: "https://carex.com/q", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p4", kind: "stat", customer: "Dyna Soft", title: "Dyna stat", stats: [{ value: "3x", label: "faster releases" }], tags: tags(["Software"]), source: "https://dyna.io", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p5", kind: "case", customer: "Evo Retail", title: "Evo story", stats: [{ value: "$2M", label: "saved" }], tags: tags(["Retail"]), source: "", approved: false, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p6", kind: "asset", customer: "", title: "The guide", stats: [], assetId: "eb1", tags: tags([]), source: "https://x.com/guide", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p7", kind: "logo", customer: "Fab Motors", title: "Fab Motors", stats: [], logo: "https://www.google.com/s2/favicons?domain=fab.com", tags: tags(["Automotive"]), source: "https://fab.com", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p8", kind: "case", customer: "Gamma Freight", title: "Gamma ships faster", stats: [{ value: "25%", label: "faster" }, { value: "", label: "empty" }], story: "Gamma story.", tags: tags(["Logistics", "Shipping"], { stages: ["aware"], sizes: ["51-200"] }), source: "https://gamma.com/c", approved: true, from: "manual", createdAt: "", updatedAt: "" },
  { id: "p9", kind: "case", customer: "Hale Insurance", title: "Hale story", stats: [], quote: "Calm renewals.", tags: tags(["Insurance"]), source: "https://hale.com/x", approved: true, from: "manual", createdAt: "", updatedAt: "" },
];
const libObj = Object.fromEntries(lib.map((p) => [p.id, p]));
const auds: any[] = [
  { match: "all", rules: [{ field: "industry", values: ["Manufacturing"] }] },
  { match: "any", rules: [{ field: "industry", values: ["Banking", "Insurance"] }, { field: "utm_campaign", values: ["spring"] }] },
  { match: "all", rules: [{ field: "title", values: ["VP", "Head of Ops"] }, { field: "size", min: 200, max: 5000 }] },
  { match: "all", rules: [{ field: "stage", values: ["interested", "won"] }, { match: "any", rules: [{ field: "country", values: ["US", "uk"] }, { field: "tier", values: ["1"] }] }] },
  { match: "any", rules: [{ field: "list", values: ["Q1 targets"] }, { field: "utm_source", values: ["linkedin", "google"] }, { field: "size", min: 1000 }, { field: "size", max: 50 }] },
  { match: "all", rules: [] },
  { match: "all", rules: [{ field: "industry", values: ["Retail", "Ecommerce", "D2C"] }, { field: "country", values: ["India"] }] },
];
const targets = [P.targetOf(null), P.targetOf(auds[0]), P.targetOf(auds[1]), P.targetOf(auds[2], { industries: ["Healthcare"] }), P.targetOf(auds[3]), P.targetOf(null, { industries: ["Automotive"] }), P.targetOf(null, { industries: ["Freight"], stages: ["aware"], sizeMin: 60 })];
const ebook: any = {
  id: "eb1", title: "The Playbook", subtitle: "How teams win", meta: "2026 · 20 pages",
  blocks: [
    { id: "b_cover", kind: "cover", title: "The Ops Playbook", text: "For <busy> teams & leads" },
    { id: "b_intro", kind: "intro", title: "", text: "Para one.\n\nPara two.\nPara three." },
    { id: "b_ch1", kind: "chapter", title: "Find every contract", text: "Text one.", items: ["One list", "Owners & dates"] },
    { id: "b_case", kind: "case", proofId: "p1", title: "", text: "" },
    { id: "b_stats", kind: "stats", title: "By the numbers", proofIds: ["p4", "p1"], proofId: "p8" },
    { id: "b_ck", kind: "checklist", title: "", items: ["Connect", "Review", "Act"] },
    { id: "b_ch2", kind: "chapter", title: "Second", text: "" },
    { id: "b_case2", kind: "case", proofId: "p5" },
    { id: "b_stats2", kind: "stats", title: "" },
  ],
  editions: [
    { id: "ed_mfg", name: "Manufacturing edition", industries: ["Manufacturing"], versionIds: ["v_x"], color: "#0E7490", blocks: { b_intro: { title: "Intro for makers" }, b_case: { proofId: "p8", title: "" }, b_ck: { items: [] } } },
    { id: "ed_bank", name: "Banking edition", industries: ["Banking", "Insurance"], versionIds: [], blocks: {} },
    { id: "ed_soft", name: "Software edition", industries: ["SaaS"], versionIds: [], blocks: { b_cover: { title: "The SaaS Playbook" } } },
  ],
  createdAt: "", updatedAt: "",
};
const ver = (id: string, name: string, audience: any, extra: any = {}) => ({ id, name, letter: name[0], color: "#d97706", audience, priority: 1, overrides: {}, status: "ready", createdAt: "", updatedAt: "", ...extra });
const page: any = {
  id: "pg1", holdout: 20, status: "live",
  sections: [
    { id: "s1", kind: "hero", f: { headline: "Hi {{company.name|there}}", sub: "For {{company.industry}} teams", eyebrow: "{{person.first_name}}" } },
    { id: "s2", kind: "case", f: { title: "Old story", body: "Body" } },
    { id: "s3", kind: "logos", f: { names: "A\nB" } },
    { id: "s4", kind: "asset", f: { asset: "eb1", title: "Guide" } },
    { id: "s5", kind: "faq", f: { title: "Questions" }, hidden: true },
    { id: "s6", kind: "quote", f: { quote: "Q", who: "W" } },
    { id: "s7", kind: "numbers", f: { items: "1 | x" } },
  ],
  parts: { "s1.sub": { how: "field", fallback: "For teams like {{company.name|yours}}" }, "s1.headline": { how: "claude", instruction: "x", max: 50 }, "s1.eyebrow": { how: "field" } },
  versions: [
    ver("v_mfg", "Manufacturing", auds[0], { priority: 2, overrides: { s1: { fields: { headline: "Made for makers, {{company.name|friend}}" } }, s2: { proof: ["p1"] }, s3: { proof: ["p2", "p7", "zzz"] }, s5: { hidden: false }, s6: { proof: ["p3"], fields: { who: "Own who" } }, s7: { proof: ["p4", "p8"] } } }),
    ver("v_bank", "Banking", auds[1], { priority: 1, overrides: { s2: { hidden: true }, s1: { image: { url: "https://img/x.png", illo: "office" } }, s4: { fields: { edition_id: "base" } } } }),
    ver("v_draft", "Draft one", auds[3], { priority: 0, status: "draft", overrides: { s1: { fields: { headline: "Draft words" } } } }),
    ver("v_vp", "Software", auds[2], { priority: 3, overrides: { s3: { proof: [] }, s4: {} } }),
    ver("v_x", "Ops", auds[4], { priority: 4 }),
  ],
};
const accounts: any[] = [
  { id: "a1", name: "Acme Steel", domain: "acme.com", industry: "Manufacturing", employees: 900, stage: "interested", tier: "1", lists: ["Q1 targets"], country: "US", tags: { "company.name": "Acme Steel", "person.first_name": "Ann", "company.country": "US" } },
  { id: "a2", name: "Bluebank", domain: "bluebank.com", industry: "Banking", employees: 12000, stage: "won", country: "United Kingdom" },
  { id: "a3", name: "Corner Shop", industry: "Retail", employees: 20, tags: {} },
];
const companyPages: any = { a1: { status: "approved", values: { "s1.headline": "Acme, meet your plan", "s1.sub": "", "s2.title": "Edited title", "s3.names": "Z" }, edited: ["s2.title"] }, a2: { status: "draft", values: { "s1.headline": "Bank words" } }, a3: { status: "draft", values: {} } };
const visitors: any[] = [
  {}, { industry: "Manufacturing" }, { industry: "  heavy manufacturing " }, { industry: "Banking", cookieId: "c1" }, { utm: { campaign: "Spring" } }, { title: "VP Sales", size: 300 },
  { title: "Head of Ops", size: 100 }, { accountId: "a1" }, { accountId: "a2" }, { accountId: "a3" }, { accountId: "zz" }, { token: "t1" }, { token: "t9" }, { version: "v_vp" }, { version: "v_draft" },
  { version: "nope", industry: "Insurance" }, { utm: { source: "LinkedIn" } }, { country: "uk", size: 30 }, { accountId: "" },
  ...["c1", "c2", "c3", "c4", "c5", "c6", "c7", "c8", "c9", "abc"].map((cookieId) => ({ industry: "Manufacturing", cookieId })),
];
const ctxs: any[] = [
  {}, { accounts }, { accounts: Object.fromEntries(accounts.map((a) => [a.id, a])), companyPages }, { accounts, companyPages, preview: true }, { accounts, fill: false },
  { keepHidden: true, proof: lib }, { proof: libObj, ebooks: { eb1: ebook } }, { accounts, companyPages, proof: lib, ebooks: { eb1: ebook }, preview: true, keepHidden: true }, { tokenToAccount: { t1: "a1" }, accounts, companyPages },
];

// ---- lp-proof -----------------------------------------------------------------------------------------------------------------
for (const s of ["https://a.co", "http://x.y/z", "ftp://a.b", "https://nodot", " https://a.co/x y", null, "HTTPS://A.CO"]) c("https_ok", [s], () => P.httpsOk(s));
const probe = [...lib, { kind: "case", title: "", stats: [], source: "https://x.co" }, { kind: "quote", customer: "", quote: "", source: "https://a.co" }, { kind: "stat", stats: [{ value: "", label: "" }], source: "https://a.co", customer: "X" }, { kind: "logo", customer: "", title: "", source: "https://a.co", stats: [] }, { kind: "asset", title: "T", source: "https://a.co", stats: [] }, { kind: "case", title: "T", customer: "C", stats: [], source: "https://a.co" }];
for (const p of probe) c("approval_problem", [p], () => P.approvalProblem(p as any));
for (const p of lib) { c("usable", [p], () => P.usable(p)); c("proof_name", [p], () => P.proofName(p)); c("proof_text", [p], () => P.proofText(p)); }
c("target_of", [null, null], () => P.targetOf(null));
for (const a of auds) { c("target_of", [a, null], () => P.targetOf(a)); c("target_of", [a, { industries: [" Healthcare ", ""], stages: ["won"], sizeMax: 99 }], () => P.targetOf(a, { industries: [" Healthcare ", ""], stages: ["won"], sizeMax: 99 })); }
const inds = [["Manufacturing"], ["Automotive"], ["banking"], ["Fintech", "Retail"], ["Health care"], [""], [], ["Legal"], ["it services"], ["Agency"]];
for (const x of inds) for (const y of inds) c("industry_score", [x, y], () => P.industryScore(x, y));
for (const k of ["case", "logos", "quote", "numbers", "asset", "hero"]) for (const t of targets) {
  const kinds = (P.KINDS_FOR as any)[k] ?? [];
  c("rank_proof", [lib, kinds, t], () => P.rankProof(lib, kinds, t));
  for (const ids of [undefined, [], ["p1"], ["p5", "zz", "p2"], ["p3", "p1"], ["p9"]]) {
    c("pick_for", [k, ids ?? null, lib, t, null], () => P.pickFor(k, ids, lib, t));
    c("fill_proof", [k, ids ?? null, libObj, t], () => P.fillProof(k, ids, libObj, t));
  }
  c("pick_for", [k, null, libObj, t, 2], () => P.pickFor(k, undefined, libObj, t, 2));
}
for (const k of ["case", "logos", "quote", "numbers", "asset", "x"]) for (const items of [[], [lib[0]], [lib[1], lib[6], lib[0]], [lib[3], lib[7]], [lib[5]], [lib[2]], [lib[8]]]) c("proof_fields", [k, items], () => P.proofFields(k, items as any));
const texts = ["We cut costs 40% and saved $2.5M in 2024.", "3x faster, 12 k users, ₹5 crore, 7 lakh", "Grew 1,200% in 18 months; 9 teams; 2019", "No numbers here", "€ 30bn and 4.5x and 10m and 2 cr", "x 99.9% uptime, 1.5 l"];
for (const t of texts) { c("numbers_in", [t], () => P.numbersIn(t)); c("unsourced", [t, ["Cut costs 40 % and $2,500,000", "3X faster", "12k users", "5 cr"]], () => P.unsourced(t, ["Cut costs 40 % and $2,500,000", "3X faster", "12k users", "5 cr"])); }
for (const t of ["Better than Ironclad", "ironclad.com is old", "We beat DocuSign.", "Nothing", "Use Ironcladder"]) c("names_competitor", [t, ["https://www.ironclad.com", "docusign.com", "ab.io"]], () => P.namesCompetitor(t, ["https://www.ironclad.com", "docusign.com", "ab.io"]));
const raw = [
  {}, null, { kind: "quote", customer: " Acme <b>Co</b> ", quote: "“Great tool”", person: "Ann", source: "https://acme.com", approved: true, tags: { industries: "Banking, Retail,banking", sizes: ["1-50", "bad"], stages: "aware\nwon\nnope" } },
  { kind: "bad", title: "T", stats: [{ value: " 40% ", label: "less" }, { value: "", label: "x" }, null], source: "http://x", approved: true, domain: "https://www.acme.com/path", assetId: "eb 1", logo: "javascript:x", photo: "https://p.co/a.jpg" },
  { title: "Only title", approved: true },
];
for (const b of raw) { c("clean_proof", [b, null], () => P.cleanProof(b)); c("clean_proof", [b, lib[0]], () => P.cleanProof(b, lib[0])); }
const html1 = `<html><head><title>Acme | Story</title><meta property="og:title" content="How Acme cut downtime 40%"><meta name="description" content="Acme&amp;Co story"><meta content="https://acme.com/i.png" property="og:image"></head>
<body><nav>Menu 99%</nav><header>Top</header><h1>How Acme cut downtime</h1><p>Acme makes steel in five plants. They had 40% downtime. After the switch, downtime fell to 3%. It took 3 weeks.</p>
<blockquote>&ldquo;It just works,&rdquo; said Jane.</blockquote><p>“Our team saves 12 hours a week,” says Jane Roe, COO.</p><div>2.5x more output</div><footer>© 2024</footer><script>var x = "99%";</script></body></html>`;
c("case_from_html", [html1, "https://acme.com/customers/acme"], () => P.caseFromHtml(html1, "https://acme.com/customers/acme"));
c("case_from_html", ["<p>Nothing</p>", "https://x.co"], () => P.caseFromHtml("<p>Nothing</p>", "https://x.co"));
c("kinds_for", [], () => P.KINDS_FOR);

// ---- lp-ebook -----------------------------------------------------------------------------------------------------------------
const vers = [null, page.versions[0], page.versions[1], page.versions[3], { id: "v_x", name: "Ops", audience: auds[5] }, { id: "v_y", name: "Fintech", audience: { match: "all", rules: [] } }];
for (const v of vers) for (const x of [undefined, "base", "ed_soft", "nope", ""]) c("edition_for", [ebook, v, x ?? null], () => E.editionFor(ebook, v as any, x));
for (const e of [null, ebook.editions[0], { id: "x" }]) { c("edition_name", [e, null], () => E.editionName(e as any)); c("edition_name", [e, ebook], () => E.editionName(e as any, ebook)); }
for (const id of [undefined, "base", "ed_mfg", "ed_bank", "nope"]) {
  c("edition_blocks", [ebook, id ?? null, lib], () => E.editionBlocks(ebook, id, lib));
  c("edition_blocks", [ebook, id ?? null, libObj], () => E.editionBlocks(ebook, id, libObj));
}
const brands: any[] = [
  { name: "Fernway", logoDarkUrl: "https://cdn.fernway.co/logo.png", colors: ["#ffffff", "#EEE000", "#1D4ED8"], fonts: { head: "Space Grotesk", body: "Inter" } },
  { name: "", colors: [], fonts: { head: "Bad<font>", body: "x" } },
  { name: "O'Neil & Co", logoDarkUrl: "http://x/logo.png", colors: ["red"], fonts: { head: "Lora", body: "Lora" } },
];
const year = new Date().getFullYear();
for (const id of [undefined, "ed_mfg", "ed_soft"]) for (const b of brands) for (const o of [{}, { pdfUrl: "https://x.co/a b.pdf?x=1&y=\"2\"", noindex: false }, { noPdf: true }])
  c("reader_html", [ebook, id ?? null, b, lib, o, year], () => E.readerHtml(ebook, id, b, lib, o));
const eb2 = { ...ebook, blocks: [{ id: "b1", kind: "chapter", title: "<x>", text: "a\n\n\nb", items: [] }], editions: [] };
c("reader_html", [eb2, null, brands[0], [], {}, year], () => E.readerHtml(eb2 as any, null, brands[0], []));
for (const o of [{ id: "ed_n", name: " Healthcare ", industries: [" Health ", ""], color: "#db2777" }, { id: "ed_m", name: "Retail Edition", industries: [], from: "ed_mfg", color: "#000000" }, { id: "ed_b", name: "X", industries: [], from: "base", color: "" }])
  c("new_edition", [ebook, o], () => E.newEdition(ebook, o));
const randQ: number[] = [0.123456789, 0.5, 0.987654321, 0.000123, 0.42, 0.31415926, 0.271828, 0.9, 0.0001, 0.77];
const rawE: any[] = [
  {}, null, { title: " <b>My</b>  ebook ", subtitle: "", meta: "2026" },
  { title: "", blocks: [{ id: "b1", kind: "cover", title: "T", text: "<p>Hi</p>" }, { kind: "nope", items: "a\n\nb\n" }, { id: "x", kind: "case", proofId: "bad id", proofIds: ["p1", "p 2", "p3"] }, { id: "b4", kind: "stats", proofId: "p1", proofIds: "p1" }],
    editions: [{ id: "base", name: "", industries: "Banking\nRetail", versionIds: ["v1", "bad id"], color: "#ABCDEF", blocks: { b1: { title: "Over" }, zz: { title: "gone" } } }, { id: "ed_ok", name: "Good", color: "red", blocks: [{ title: "arr" }] }] },
  { subtitle: "Sub", meta: "", editions: "x" },
];
for (const b of rawE) for (const cur of [undefined, ebook]) {
  let i = 0; const used: string[] = [];
  const orig = Math.random; Math.random = () => { const v = randQ[i++ % randQ.length]!; used.push(v.toString(36).slice(2, 6)); return v; };
  const out = E.cleanEbook(b, cur); Math.random = orig;
  cases.push({ f: "clean_ebook", a: norm([b, cur ?? null, used]), o: norm(out) });
}
for (const ed of ["ed_mfg", "ed_bank", "base", "nope"]) for (const bl of ["b_intro", "b_case", "b_ck", "b_ch1", "zz"]) {
  c("changed_fields", [ebook, ed, bl], () => E.changedFields(ebook, ed, bl));
  c("block_for", [ebook, ed, bl], () => E.blockFor(ebook, ed, bl));
}
const patches: any[] = [
  {}, { title: "New", subtitle: "S2" }, { blocks: [{ id: "b1", kind: "cover", title: "x" }] },
  { base: { b_intro: { title: "Base intro", kind: "chapter", junk: 1 }, b_ch1: null, nope: { title: "x" } } },
  { eds: { base: { name: "x" }, ed_bank: null, ed_new: { name: "New edition", color: "#123456", blocks: { b_intro: { title: "N", text: "" } } }, ed_noname: { color: "#111111" },
    ed_mfg: { name: "Mfg", industries: ["A"], versionIds: [], color: null, blocks: { b_intro: null, b_case: { proofId: "p9", title: "", items: [] }, b_ch1: { title: "T", text: "X", junk: 2 } } } } },
  { eds: { ed_soft: { color: "", blocks: { b_cover: { title: "" } } } }, meta: "m" },
];
for (const p of patches) c("apply_ebook_patch", [ebook, p], () => E.applyEbookPatch(clone(ebook), clone(p)));
c("apply_ebook_patch", [{ title: "T", subtitle: null, blocks: [], editions: [] }, {}], () => E.applyEbookPatch({ title: "T", subtitle: null, blocks: [], editions: [] } as any, {}));

// ---- abm-ad -------------------------------------------------------------------------------------------------------------------
for (const t of ["Hi {company}", "{company} in {industry}", "{industry}!", "no tags", "{Company}"]) for (const a of [{ name: "Acme" }, { name: "Acme", industry: "Retail" }, { name: "", industry: "x" }]) c("fill", [t, a], () => AD.fill(t, a));
const adTexts = [{ headline: "Acme cut costs 40% in 2024", line: "See how [Company] did it", button: "Book a demo now please ok" }, { headline: "x".repeat(71), line: "y".repeat(91), button: "Go" }, { headline: "Beat Ironclad", line: "{company} grows 3x", button: "See" }, { headline: "Fine", line: "Fine words", button: "Go" }];
for (const v of adTexts) c("check_ad", [v, "costs fell 40% at Acme; 3x", ["ironclad.com", "docusign.com"]], () => AD.checkAd(v, "costs fell 40% at Acme; 3x", ["ironclad.com", "docusign.com"]));
c("ad_out", [], () => AD.AD_OUT);

// ---- lp-results ---------------------------------------------------------------------------------------------------------------
for (const z of [-3, -1.96, -0.5, 0, 0.3, 1, 1.645, 2.5, 4, 8]) c("norm_cdf", [z], () => R.normCdf(z));
const tp = [[10, 100, 5, 100], [0, 0, 0, 0], [50, 400, 30, 380], [12, 150, 12, 150], [3, 200, 9, 210], [100, 100, 0, 100]];
for (const x of tp) c("two_proportion", x, () => R.twoProportion(x[0]!, x[1]!, x[2]!, x[3]!));
const vds = [[{ visitors: 0, fills: 0 }, { visitors: 0, fills: 0 }], [{ visitors: 150, fills: 20 }, { visitors: 120, fills: 5 }], [{ visitors: 1500, fills: 90 }, { visitors: 1400, fills: 70 }], [{ visitors: 800, fills: 20 }, { visitors: 900, fills: 60 }], [{ visitors: 1000, fills: 50 }, { visitors: 1000, fills: 50 }], [{ visitors: 2000, fills: 130 }, { visitors: 1800, fills: 95 }], [{ visitors: 99, fills: 40 }, { visitors: 500, fills: 4 }]];
for (const [t, k] of vds) c("verdict", [t, k], () => R.verdict(t!, k!));
const rin: any = {
  range: 30, holdout: 20, totalVisitors: 5200,
  versions: [{ id: "v1", name: "Mfg", letter: "M", color: "#d97706", status: "ready" }, { id: "v2", name: "Bank", letter: "K", color: "#0e7490", status: "ready" }, { id: "v3", name: "Draft", letter: "D", color: "#7c3aed", status: "draft" }, { id: "v4", name: "Off", letter: "O", color: "#db2777", status: "draft" }],
  rows: [
    { version_id: "v1", holdout: false, would_be: null, visitors: 1500, views: 2100, fills: 120 }, { version_id: "base", holdout: true, would_be: "v1", visitors: 400, views: 500, fills: 14 },
    { version_id: "v2", holdout: false, would_be: null, visitors: 300, views: 420, fills: 12 }, { version_id: "base", holdout: true, would_be: "v2", visitors: 90, views: 100, fills: 3 },
    { version_id: "v3", holdout: false, would_be: null, visitors: 10, views: 12, fills: 0 }, { version_id: "base", holdout: false, would_be: null, visitors: 2500, views: 3000, fills: 60 },
    { version_id: "company:a1", holdout: false, would_be: null, visitors: 30, views: 80, fills: 2 }, { version_id: "v_gone", holdout: false, would_be: null, visitors: 50, views: 60, fills: 1 },
  ],
  companies: [{ account_id: "a1", first_view: "2026-12-01T10:00:00.000Z", last_at: "2026-12-10T10:00:00.000Z", views: 12, fills: 1, version_id: "company:a1", events: [[1765400000, "form", "company:a1"], [1765300000, "view", "v1"], [1765200000, "view", "v_gone"], [1765100000, "view", "base"]] },
    { account_id: "a2", first_view: null, last_at: "2026-12-11T10:00:00.000Z", views: 3, fills: 0, version_id: "v2", events: [] }, { account_id: "zz", first_view: null, last_at: "", views: 1, fills: 0, version_id: "base", events: [] }],
  accounts: [{ id: "a1", name: "Acme", domain: "Acme.com", logo: "https://l/a.png" }, { id: "a2", name: "Bluebank", domain: "bluebank.com" }, { id: "a3", name: "Corner" }, { id: "a4", name: "Dyna", domain: "dyna.io" }],
  deals: [{ domain: "acme.com", amount: 50000, currency: "usd" }, { domain: "dyna.io", amount: 20000, currency: "USD" }, { domain: "bluebank.com", amount: 9000, currency: "EUR" }, { domain: "x.com", amount: 1000, currency: null }],
};
for (const x of [rin, { ...rin, deals: [] }, { ...rin, rows: rin.rows.slice(0, 2).map((r: any) => ({ ...r, visitors: r.visitors * 10, fills: r.fills * 8 })), deals: undefined }, { ...rin, rows: [], companies: [], range: 7 }, { ...rin, deals: [{ domain: "zz.com", amount: 0, currency: "USD" }] }])
  c("build_results", [x, NOW], () => R.buildResults({ ...x, now: new Date(NOW) }));

// ---- lp-results-more ----------------------------------------------------------------------------------------------------------
for (const m of [{ crm: false, n: 0, by: {}, fills: 4 }, { crm: true, n: 0, by: {}, fills: 0 }, { crm: false, n: 3, by: { booking: 2, click: 1 }, fills: 1 }, { crm: true, n: 5, by: { deal: 2, meeting: 1, booking: 2, click: 0 }, fills: 9 }]) c("meetings_card", [m], () => RM.meetingsCard(m as any));
for (const s of ["Acme Steel, Inc.", "Smith & Sons LLC", "  The  Ö Company ltd ", null, "GmbH", "Big-Co Corp."]) c("norm_name", [s], () => RM.normName(s));
for (const s of ["https://www.Acme.com/path?x", "acme.com", " HTTP://sub.x.io#a ", null, "www.a.b/c"]) c("host_of", [s], () => RM.hostOf(s));
const macc = [{ id: "a1", name: "Acme Steel Inc", domain: "https://acme.com", emails: ["Ann@acme.com "], crmId: "111", zohoId: "z9" }, { id: "a2", name: "Bluebank", domain: "bluebank.com" }, { id: "a3", name: "Twin", domain: "twin-a.com" }, { id: "a4", name: "Twin", domain: "twin-b.com" }, { id: "a5", name: "Gmail Shop", domain: "gmail.com" }];
const bm = RM.bookingMatcher(macc as any), am = RM.accountMatcher(macc as any);
for (const b of [{ email: "ann@acme.com" }, { email: "bob@acme.com" }, { dom: "www.bluebank.com" }, { email: "x@gmail.com" }, { company: "Acme Steel" }, { company: "Twin" }, { company: "B" }, {}, { dom: "", email: "z@twin-b.com" }]) c("booking_matcher", [macc, b], () => bm(b as any));
for (const x of [{ ids: ["company:111"] }, { ids: ["hubspot:company:111"] }, { ids: ["zoho_crm:account:z9"] }, { ids: ["salesforce:x"], key: "bluebank.com" }, { key: "gmail.com" }, { name: "Acme Steel, Inc." }, { name: "Twin" }, { name: null, key: null, ids: null }]) c("account_matcher", [macc, x], () => am(x as any));
const secs = [{ id: "s1", kind: "hero", f: { title: "Top" } }, { id: "s2", kind: "benefits", f: { title: "What’s <b>inside</b> {{company.name|x}}" } }, { id: "s3", kind: "case", f: { title: "A very long title that goes on and on and on" } }, { id: "s4", kind: "cta" }, { id: "s5", kind: "faq", f: { title: "**Q**" } }, { id: "s6", kind: "weird" }];
for (const s of [...secs, null]) c("section_label", [s], () => RM.sectionLabel(s as any));
for (const [r, sn] of [[[], []], [["s2", null, "s4", "zz"], [["s1", "s2"], null, ["s2", "s3", "s9"]]], [[null], [null]], [["s6"], [["s1", "s2", "s3", "s4", "s5", "s6"]]]] as any[]) c("read_to", [secs, r, sn], () => RM.readTo(secs as any, r, sn));

// ---- lp-versions --------------------------------------------------------------------------------------------------------------
for (const s of ["", "a", "c1:pg1", "cookie-ü-✓:page", "abc:pg1", "😀"]) c("bucket", [s], () => V.bucket(s));
for (const [k, p, pct] of [["c1", "pg1", 20], ["c2", "pg1", 0], ["c3", "pg1", 100], ["c4", "pg2", 50]] as const) c("in_holdout", [k, p, pct], () => V.inHoldout(k, p, pct));
for (const [n, t] of [["Manufacturing", []], ["Banking", ["A", "b"]], ["123", []], ["", ["A", "C", "D"]], ["bbb", Array.from("ACDEFGHIJKLMNOPQRSTUVWXYZ")]] as any[]) c("letter_for", [n, t], () => V.letterFor(n, t));
for (const vs of [[], [{ color: "#D97706" }], [{ color: "#d97706" }, { color: "#0e7490" }], V.PALETTE.map((p: any) => ({ color: p.hex })), V.PALETTE.slice(1).map((p: any) => ({ color: p.hex })).concat([{ color: "#000000" }])]) c("color_for", [vs], () => V.colorFor(vs as any));
const conds = [{ field: "industry", values: ["A"] }, { field: "industry", values: ["A", " B ", "C", ""] }, { field: "size", min: 200, max: 5000 }, { field: "size", min: 1000 }, { field: "size", max: 50 }, { field: "size" }, { field: "title", values: ["VP", "Head"] }, { field: "list", values: ["x"] }, { field: "list", values: ["x", "y"] }, { field: "tier", values: ["1"] }, { field: "stage", values: ["won", "sales", "custom"] }, { field: "utm_source", values: ["li"] }, { field: "utm_campaign", values: ["c"] }, { field: "country", values: ["US"] }];
for (const x of conds) c("cond_words", [x], () => V.condWords(x as any));
for (const a of [...auds, { match: "any", rules: [] }]) c("audience_words", [a], () => V.audienceWords(a));
const facts = [{}, { industry: "Manufacturing" }, { industry: "Banking", utmCampaign: "SPRING" }, { title: "Senior VP of Sales", size: 300 }, { title: "head of ops", size: 6000 }, { stage: "won", country: "usa" }, { stage: "interested", tier: "1", country: "Germany" }, { lists: ["q1 targets"] }, { utmSource: "Google" }, { size: 20 }, { size: 1000 }, { industry: "retail", country: "IN" }, { industry: "e" }];
for (const a of auds) for (const f of facts) c("match_audience", [a, f], () => V.matchAudience(a, f as any));
c("account_audience", [accounts[0]], () => V.toAudienceAccount(accounts[0]));
c("account_audience", [{ id: "x", name: "N" }], () => V.toAudienceAccount({ id: "x", name: "N" } as any));
for (const v of [null, ...page.versions]) for (const keep of [false, true]) for (const lb of [null, { proof: lib }, { proof: libObj, ebooks: { eb1: ebook } }, { ebooks: { eb1: ebook } }])
  c("apply_overrides", [page.sections, v, keep, lb], () => V.applyOverrides(clone(page.sections), v ? clone(v) : null, keep, lb ?? undefined));
const mo: any[] = [
  [{}, { s1: { fields: { a: "x", b: 2 } } }], [{ s1: { fields: { a: "x" }, hidden: true } }, { s1: { fields: { a: null } } }], [{ s1: { hidden: true, proof: ["p1"] } }, { s1: { hidden: null, proof: [] } }],
  [{ s1: { fields: { a: "x" } }, s2: { hidden: false } }, { s2: null, s3: { image: { url: "u" } }, s1: { image: { illo: "i", url: "" } } }], [{ s1: { image: { url: "u" } } }, { s1: { image: null }, s4: { proof: Array.from({ length: 25 }, (_, i) => `p${i}`) } }],
  [{ s1: { fields: { a: "x" } } }, { s1: { fields: {} } }], [{}, { s9: {} }],
];
for (const [cur, p] of mo) c("merge_overrides", [cur, p], () => V.mergeOverrides(clone(cur), clone(p)));
const fr: any[] = [
  { sections: [{ id: "s1", kind: "hero", f: {} }, { id: "s2", kind: "case", f: {} }], parts: { "s1.headline": { how: "rule", rules: [{ if: " heavy  manufacturing ", then: "For [Company] makers" }, { if: "Banking", then: "Banks" }, { if: "", then: "x" }, { if: "y", then: " " }] }, "s2.title": { how: "stage", byStage: { won: "Thanks {company}", aware: "", interested: "Hi" } }, "s1.sub": { how: "rule", rules: [{ if: "Banking", then: "Bank sub" }] }, "zz.title": { how: "rule", rules: [{ if: "Retail", then: "r" }] }, "s1.x": { how: "field" } }, updatedAt: "2026-01-01T00:00:00.000Z" },
  { sections: [{ id: "s1", kind: "hero", f: {} }], parts: {}, versions: [{ id: "v1", name: "Old", letter: "O", color: "#d97706", audience: auds[0], priority: 7, overrides: {}, status: "ready", createdAt: "", updatedAt: "" }] },
  { sections: [{ id: "s1", kind: "hero", f: {} }], parts: { "s1.a": { how: "stage", byStage: { sales: "S", target: "T" } } }, versions: [{ id: "v1", name: "Amber", letter: "A", color: "#d97706", audience: auds[0], priority: 1, overrides: {}, status: "ready", createdAt: "", updatedAt: "" }] },
];
for (const p of fr) c("fold_rules", [p], () => V.foldRules(clone(p)));
const tokenFn = (ctx: any) => (ctx.tokenToAccount ? { ...ctx, tokenToAccount: (t: string) => ctx.tokenToAccount[t] } : ctx);
for (const v of visitors) for (const ctx of ctxs) c("resolve", [page, v, ctx], () => V.resolve(clone(page), v, tokenFn(clone(ctx))));
const page2 = { ...page, id: undefined, holdout: undefined };
for (const v of visitors.slice(-10)) c("resolve", [page2, v, {}], () => V.resolve(clone(page2) as any, v, {}));
c("resolve", [{ id: "p0", sections: [], parts: {} }, {}, {}], () => V.resolve({ id: "p0", sections: [], parts: {} } as any));
for (const [r, t, tg] of [[{ fallback: "Hi {{company.name|you}}" }, "Hey {{person.first_name}}", null], [{ fallback: "" }, "Hey {{person.first_name}}", { "person.first_name": "Ann" }], [null, "Hey {{person.first_name}}", null], [{ fallback: "F" }, "No tags", null]] as any[]) c("fill_part", [r, t, tg], () => V.fillPart(r ?? undefined, t, tg));
const ca: any[] = [null, {}, { match: "any", rules: [{ field: "industry", values: [" <b>Bank</b>ing ", "", null] }, { field: "evil" }, { field: "size", min: "200", max: -1 }, { field: "size", min: "x" }, { field: "size", min: null, max: "50" }, { field: "title", values: "VP" }, { field: "tier", values: [] }, { rules: [{ rules: [{ rules: [{ field: "stage", values: ["won"] }] }, { field: "stage", values: ["won"] }] }] }, { rules: [] }] },
  { rules: Array.from({ length: 25 }, (_, i) => ({ field: "industry", values: [`I${i}`] })) }];
for (const a of ca) c("clean_audience", [a], () => V.cleanAudience(a));

// ---- lp -----------------------------------------------------------------------------------------------------------------------
c("fields", [], () => L.FIELDS); c("kind_label", [], () => L.KIND_LABEL);
for (const s of ["Hello World", "Ünïcödé — page!", "  --x--  ", "", "ŁÓDŹ ﬁ", "a".repeat(80), "Ⅻ①"]) c("slugify", [s], () => L.slugify(s));
for (const s of ["a\n b \n\n c ", "", null]) c("lines", [s], () => L.lines(s as any));
c("cells", [" a | b|| c "], () => L.cells(" a | b|| c "));
const lpAcc: any[] = [{ id: "a1", name: "Acme Steel", domain: "acme.com", industry: "Heavy Manufacturing", employees: 1500, stage: "won", tags: { "person.first_name": "Ann", "company.name": "Acme Steel Co", "x.empty": "" }, facts: [{ text: "Acme grew 40% in 2025" }], angle: "3 plants" },
  { id: "a2", name: "Bo", employees: 0, stage: "aware" }, { id: "a3", name: "Corner", industry: "Retail", employees: 45 }];
for (const a of lpAcc) c("tag_values", [a, "Fernway"], () => L.tagValues(a, "Fernway"));
for (const a of lpAcc) for (const t of ["Hi {{company.name}}", "For [Company] in [industry]", "Hi {{person.first_name}}", "{{company.size|lots of}} people {{you.name}}"]) c("fill_field", [t, a, "Fernway"], () => L.fillField(t, a, "Fernway"));
const lpPage: any = {
  sections: [{ id: "s1", kind: "hero", f: { headline: "For {company}", sub: "Hi [First name] at [Company]" } }, { id: "s2", kind: "case", f: { title: "Story" } }],
  parts: { "s1.headline": { how: "field" }, "s1.sub": { how: "field", text: "Hi {{person.first_name}} at {{company.name}}", fallback: "Hi there at {company}" }, "s2.title": { how: "rule", rules: [{ if: "manufacturing", then: "Makers: [Company]" }, { if: "", then: "x" }] }, "s2.body": { how: "stage", byStage: { won: "Thanks {company}", aware: "Hey" } },
    "s9.x": { how: "field" }, "m1.text": { how: "field", fallback: "fb" }, "s1.eyebrow": { how: "claude", max: 20 }, "s2.label": { how: "rule" } },
  site: { marks: [{ id: "m1", label: "Marked text", fp: "Old {{company.name}} words" }] }, seo: { title: "T [Company]", description: "D" }, updatedAt: "2026-02-02T00:00:00.000Z",
};
for (const a of lpAcc) c("computed", [lpPage, a, "Fernway"], () => { const r = L.computed(lpPage, a, "Fernway"); return [r.values, r.why]; });
c("migrate_page", [lpPage], () => L.migratePage(clone(lpPage)));
c("migrate_page", [{ sections: [{ id: "s1", kind: "hero", f: { a: "{you} × Your company" } }], parts: { "s1.a": { how: "rule", rules: [{ if: "x" }] } } }], () => L.migratePage({ sections: [{ id: "s1", kind: "hero", f: { a: "{you} × Your company" } }], parts: { "s1.a": { how: "rule", rules: [{ if: "x" }] } } } as any));
for (const id of ["s1.headline", "s1.nope", "m1.text", "s9.x", "s2"]) { c("original", [lpPage, id], () => L.original(lpPage, id)); c("part_label", [lpPage, id], () => L.partLabel(lpPage, id)); }
for (const [vals, s, k] of [[{ "s1.headline": "V" }, "s1", "headline"], [{ "s1.headline": "" }, "s1", "headline"], [null, "s1", "sub"], [{}, "s9", "x"]] as any[]) c("shown", [lpPage, vals, s, k], () => L.shown(lpPage, vals, s, k));
const cvPage: any = { sections: [{ id: "s1", kind: "hero", f: {} }, { id: "s2", kind: "quote", f: {} }], parts: { "s1.headline": { how: "claude", max: 20 }, "s1.sub": { how: "claude" }, "s2.quote": { how: "field", max: 5 } } };
for (const vals of [{ "s1.headline": "Acme grew 40% fast, really really fast", "s1.sub": "Beats Ironclad; [blank]; ACME STEEL 12 sites", "s2.quote": "{company} {{x" }, { "s1.headline": "Acme Steel Inc wins 3x", "s1.sub": "acmesteel is great", "zz.x": "1" }, { "s1.sub": "Acme Steel grew 40% in 2025 with 3 plants" }])
  c("check_version", [cvPage, lpAcc[0], vals, ["https://ironclad.com", "", "docusign.com"]], () => L.checkVersion(cvPage, lpAcc[0], vals, ["https://ironclad.com", "", "docusign.com"]));

// ---- lp-ads -------------------------------------------------------------------------------------------------------------------
for (const s of ["Spring 1:1 Campaign", "1 : few ABM — Q1", "Ünïcödé_ads  --  x", "", "!!!", "a".repeat(60), "Retarget 11:12 ok", "1:FEW"]) c("slug", [s], () => A.slug(s));
const pads = [{ id: "a1", campaign: "spring" }, { id: "a2", campaign: "spring-2" }, { id: "a3", campaign: "fall" }];
for (const [w, self] of [["Spring", undefined], ["Spring", "a1"], ["Winter", undefined], ["Fall", "a3"]] as any[]) c("free_campaign", [w, pads, self ?? null], () => A.freeCampaign(w, pads, self));
const urls = ["https://acme.com/lp/demo", "https://acme.com/lp/demo/?v=old&x=1&v=dup", "https://acme.com:8443/p?utm_source=a+b#top", "not a url", "https://acme.com/p?q=a%20b&r=ü"];
const adsL = [{ platform: "linkedin", campaign: "spring", versionId: "v_mfg", content: "c1" }, { platform: "google", campaign: "brand & more", versionId: "base" }, { platform: "tiktok", campaign: "x y", versionId: "", content: "" }, { platform: "meta", campaign: "m", versionId: "v_draft" }];
for (const u of urls) for (const ad of adsL) { const l = A.trackedLink(u, ad as any); cases.push({ f: "tracked_link", a: [u, ad], o: l }); c("read_link", [l], () => A.readLink(l)); }
c("read_link", ["nope"], () => A.readLink("nope"));
const pageAd = { ...page, status: "draft" };
for (const ad of [{ id: "x", versionId: "v_mfg", campaign: "spring", platform: "linkedin" }, { id: "y", versionId: "v_draft", campaign: "d", platform: "google" }, { id: "z", versionId: "gone", campaign: "g", platform: "x" }, { id: "w", versionId: "base", campaign: "spring", platform: "meta" }]) for (const pg of [page, pageAd])
  for (const l of ["https://acme.com/lp?v=v_mfg", "https://acme.com/lp?utm_campaign=spring", "https://acme.com/lp?v=v_draft", "https://acme.com/lp"]) {
    c("lands_on", [pg, l], () => A.landsOn(pg, l)); c("link_problems", [pg, ad, l], () => A.linkProblems(pg, ad as any, l));
  }
c("ad_audience", [{ campaign: "spring" }], () => A.adAudience({ campaign: "spring" }));
for (const v of page.versions) for (const ad of [{ platform: "linkedin", campaign: "spring" }, { platform: "google", campaign: "x" }]) c("utm_catches", [v, ad], () => A.utmCatches(v, ad as any));
for (const a of [{}, { clicks: 5, impressions: 99 }, { clicks: 5, impressions: 100 }, { clicks: 0, impressions: 1000 }, { impressions: 500 }]) c("ctr_of", [a], () => A.ctrOf(a));
const choices = [{ id: "pg1", url: "https://acme.com/lp/demo/", status: "live", versions: [{ id: "v1", status: "ready", industries: ["Banking"] }, { id: "v2", status: "draft", industries: ["Retail"] }] }, { id: "pg2", url: "bad url", status: "draft", versions: [] }, { id: "pg3", url: "https://acme.com:8080/x", status: "draft", versions: [] }];
for (const u of [null, "", "  ", "nope", "https://acme.com/lp/demo", "https://acme.com/lp/demo//?a=tok", "https://acme.com/lp/demo?v=v1", "https://acme.com/lp/demo?v=v2", "https://acme.com/lp/demo?v=v9", "https://acme.com:8080/x/", "https://other.com/lp/demo", "https://acme.com/x"]) {
  c("read_landing", [u, choices], () => A.readLanding(u, choices as any));
  const l = A.readLanding(u, choices as any); c("landing_warnings", [l, choices], () => A.landingWarnings(l, choices as any));
}
c("landing_warnings", [{ kind: "page", pageId: "gone", versionId: "base" }, choices], () => A.landingWarnings({ kind: "page", pageId: "gone", versionId: "base" }, choices as any));
for (const a of [...auds, null]) c("industries_of", [a], () => A.industriesOf(a ?? undefined));
for (const i of [null, "", " banking ", "Retail", "x"]) c("version_for_industry", [choices[0], i], () => A.versionForIndustry(choices[0] as any, i));
for (const [u, v, t] of [["https://acme.com/lp", "v_mfg", undefined], ["https://acme.com/lp?x=1", "company", "tok 1"], ["https://acme.com/lp", "company", undefined], ["bad", "company", "t"], ["https://acme.com/lp", "base", "t"]] as any[]) c("campaign_link", [u, v, { name: "Q1 1:1 Push", id: "cmp9" }, t ?? null], () => A.campaignLink(u, v, { name: "Q1 1:1 Push", id: "cmp9" }, t));

// ---- lp-designs / lp-samples ----------------------------------------------------------------------------------------------------
c("design_keys", [], () => D.DESIGNS.map((d: any) => d.key));
for (const t of [...D.DESIGN_TYPES.map((x: any) => x.key), "nope"]) { c("designs_for", [t], () => D.designsFor(t).map((d: any) => ({ key: d.key, type: d.type, name: d.name, hint: d.hint, topic: d.topic }))); c("design_type_label", [t], () => D.designTypeLabel(t)); }
for (const d of D.DESIGNS) c("design_theme", [d.key], () => D.designTheme(d));
for (const k of [...Object.keys(S.TOPICS), "nope"]) { const t = S.topicOf(k); c("topic_of", [k], () => t); c("firms_for", [t], () => S.firmsFor(t)); for (const m of ["dashboard", "analytics", "pipeline", "report", "table", "chat", "mobile", "map", "calendar", "x"]) { c("shot_for", [t, m, null], () => S.shotFor(t, m)); c("shot_for", [t, m, "My title"], () => S.shotFor(t, m, "My title")); } }

// ---- seq: section ids (fromTemplate / fromDesign share the counter; Date.now pinned) ---------------------------------------------
const seeds: any[] = [
  { you: "Fernway", offer: "Contract Software", buyer: "legal teams", proofTitle: "Acme cut review time 60%", proofBody: "Before: email. After: one place.", proofMetric: "60%", customers: ["Acme", "Bluebank", "Carex", "Dyna", "Evo", "Fab", "Gamma", "Hale", "Ivy"], competitor: "Ironclad" },
  { you: "Fernway", offer: "Renewals", buyer: "", customers: [] },
  { you: "X Co", offer: "ÜBER Tools", buyer: "ops", proofTitle: "", customers: ["Only One"] },
];
const sq = (f: string, a: unknown[], run: () => unknown) => { const args = norm(a); seq.push({ f, a: args, o: norm(run()) }); };
for (const t of L.TEMPLATES) for (const s of seeds) sq("from_template", [t.key, s, NOW], () => L.fromTemplate(t.key, s, new Date(NOW)));
sq("from_template", ["nope", seeds[0], NOW], () => L.fromTemplate("nope", seeds[0], new Date(NOW)));
for (const d of D.DESIGNS) for (const s of seeds) for (const bc of [false, true]) sq("from_design", [d.key, s, NOW, bc], () => D.fromDesign(d.key, s, new Date(NOW), { brandColors: bc }));
sq("from_design", ["nope", seeds[1], NOW, false], () => D.fromDesign("nope", seeds[1], new Date(NOW)));
for (let i = 0; i < 3; i++) sq("sid", [NOW + i], () => { Date.now = () => NOW + i; const r = L.sid(); Date.now = () => NOW; return r; });

Date.now = realNow;
writeFileSync(process.argv[2]!, JSON.stringify({ now: NOW, cases, seq }) + "\n");
console.log(`${cases.length} cases, ${seq.length} seq`);
