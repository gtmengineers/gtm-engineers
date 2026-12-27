// Node's list planner (pipeline/outbound/listplan.ts + liststeps.ts) on fixed inputs, for
// crates/areas/tests/listplan_vectors.rs. Run from .pa-ref (the Node app root) with WRITER unset (the demo stand-in):
//   tsx gen-listplan.mts <out.json> <scratch dir>
// The helpers these files keep private are exported from a copy written to <scratch dir> (imports pointed back at the
// real files); look-ups are answered from canned lists and recorded; the shared ranking is left out (it has its own
// port); `think` can be handed the AI's raw answer.
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";

const R = process.cwd();
const out = process.argv[2];
const dir = process.argv[3];
mkdirSync(dir, { recursive: true });

writeFileSync(join(dir, "stub-data.mts"), `
export async function callOperation(op: any, input: any, opts: any) {
  const g = globalThis as any;
  g.__calls.push({ op: op.id, input: JSON.parse(JSON.stringify(input)), col: opts.columnKey });
  const q = g.__canned[op.id] ?? [];
  return q.length ? q.shift() : { kind: "miss", costUsd: 0 };
}
`);
writeFileSync(join(dir, "stub-shared.mts"), `
export async function rankSources(_ws: string, _b: any, sources: any[]) { return { sources: sources.map((s) => ({ ...s, shared: null })), view: { market: "", senders: 0, stats: new Map() } }; }
`);

const rewrite = (src: string, extra: string) => src
  .replace(/from "\.\.\/engine\/data"/g, `from "${join(dir, "stub-data.mts")}"`)
  .replace(/import\("\.\/shared"\)/g, `import("${join(dir, "stub-shared.mts")}")`)
  .replace(/from "\.\/listplan"/g, `from "${join(dir, "listplan.mts")}"`)
  .replace(/from "\.\.\//g, `from "${R}/pipeline/`)
  .replace(/import\("\.\.\//g, `import("${R}/pipeline/`)
  .replace(/from "\.\//g, `from "${R}/pipeline/outbound/`)
  .replace(/import\("\.\//g, `import("${R}/pipeline/outbound/`)
  .replace(/from "@\//g, `from "${R}/`)
  .replace(/import\("@\//g, `import("${R}/`)
  + extra;
const lp = rewrite(readFileSync(`${R}/pipeline/outbound/listplan.ts`, "utf8"), "\nexport { breakDown, MODE, WHY, ordered };\n")
  .replace(`if (writer() === "demo") return demo();`, `if ((globalThis as any).__raw !== undefined) return (globalThis as any).__raw; if (writer() === "demo") return demo();`);
writeFileSync(join(dir, "listplan.mts"), lp);
const ls = rewrite(readFileSync(`${R}/pipeline/outbound/liststeps.ts`, "utf8"), "\nexport { lines, demoCriteria, fitQuestion, demoFacts, factSpec, pathExpr, siteEmailConfig, siteUsd, slug };\n");
writeFileSync(join(dir, "liststeps.mts"), ls);

const LP = await import(join(dir, "listplan.mts"));
const LS = await import(join(dir, "liststeps.mts"));
const RG = await import(`${R}/pipeline/outbound/registries.ts`);
const G = globalThis as any;
const plain = (x: any) => JSON.parse(JSON.stringify(x));

// ---- 1. Breakdown: the stand-in from the offer and ICP, and the AI's raw answer cleaned up.
const offers: [string, any][] = [
  ["Contract management software for law firms", { industries: ["Legal services"], titles: ["Managing Partner", "COO"], countries: ["United States"], employees_min: 10, employees_max: 200 }],
  ["Patient scheduling platform for dental clinics", null],
  ["HVAC dispatch app", {}],
  ["Compliance tools", { industries: ["Banking", "Insurance", "Fintech", "Healthcare"], titles: [] }],
  ["  AI research tools for biotech startups  ".trim(), { industries: [] }],
  ["Services", { titles: null, countries: ["Texas"] }],
  ["éclair supply platform for cafés and spa owners", null],
];
const breakdownMock = [];
for (const [offer, icp] of offers) { G.__raw = undefined; breakdownMock.push({ offer, icp, out: plain(await LP.breakDown("ws", offer, icp)) }); }
const raws: any[] = [
  { who: "Ops leads at law firms", niche: "Law firms", industries: ["Legal", " ", null, 5, "Law"], titles: ["COO"], locations: ["United States"], size_min: "20", size_max: 0, pain: "Lost contracts", why_now: "Audit", words: ["a", "b", "c", "d", "e", "f"], local: 0, too_broad: "", source_queries: ["q1", "q2"], maps_query: "", places: "Austin" },
  { niche: "x".repeat(100), industries: "Legal", size_min: null, size_max: "abc", local: "yes", too_broad: 3, maps_query: 7, places: ["Austin", "Denver", "", "Tampa", "a", "b", "c", "d", "e", "f", "g", "h"] },
  {},
  { who: 12, niche: null, size_min: "1e400", size_max: [50], local: true, source_queries: [1, 2, 3, 4, 5, 6, 7, 8] },
];
const breakdownRaw = [];
for (const raw of raws) { G.__raw = raw; breakdownRaw.push({ raw, offer: "Contract software", out: plain(await LP.breakDown("ws", "Contract software", null)) }); }
G.__raw = undefined;

// ---- 2. Market for a count.
const market = [0, 150, 2999, 3000, 45_000, 199_999, 200_000, 1_234_567].map((about) => {
  const mode = LP.modeFor(about);
  return { about, out: { about, mode, why: LP.WHY[mode](about.toLocaleString("en-US")), ...LP.MODE[mode] } };
});

// ---- 3. Registries.
const bs = [
  ...breakdownMock.map((x) => x.out), ...breakdownRaw.map((x) => x.out),
  { who: "Owners", niche: "Dental practices", industries: ["Dentistry"], words: [], locations: ["United States"], places: ["Austin, TX"] },
  { who: "BD leads at federal contractors", niche: "Government contractors & defence", industries: [], words: ["gsa"], locations: [], places: [] },
  { who: "Founders", niche: "Deep tech startups", industries: ["Robotics"], words: [], locations: ["Boston"], places: [] },
  { who: "CFOs", niche: "Enterprise software", industries: ["SaaS"], words: [], locations: ["california"], places: [], size_min: 500 },
  { who: "x", niche: "", industries: ["Physical therapy clinics", "Health"], words: ["public companies"], locations: ["Ohio"], places: [] },
];
const registries = bs.map((b) => ({ b, out: RG.registriesFor(b) }));
const notCompany = [["sbir", "Department of Energy"], ["sbir", "Acme Robotics"], ["sbir", " U.S. Navy"], ["sbir", "Small Business Administration"], ["nppes", "Department of Energy"], [undefined, "National Labs"], ["sbir", "National Robotics Inc"], ["sbir", "Institute of Things LLC"]]
  .map(([k, n]) => ({ key: k ?? null, name: n, out: RG.notACompany(k, n as string) }));

// ---- 4. findSources (before ranking): canned search results, the stand-in pick.
const serp = (q: string, n: number) => [
  { title: `${q} Association | Member Directory`, url: `https://www.${n}assoc.org/members/?page=1#top`, snippet: `Find a member near you (${q}).` },
  { title: `Find a Provider – ${q}`, url: `https://find${n}.com/providers/`, snippet: "" },
  { title: "Wikipedia", url: `https://en.wikipedia.org/wiki/${n}`, snippet: "Encyclopedia" },
  { title: "Blog post", url: `https://blog${n}.example.com/top-10`, snippet: "Our picks" },
  { title: "Dup", url: `https://www.${n}assoc.org/members`, snippet: "dup" },
  { title: "Bad link", url: "not a url", snippet: "member" },
  { title: "LinkedIn", url: "https://www.linkedin.com/company/x", snippet: "member directory" },
  { title: "", url: `https://exhibitors${n}.events.com/list`, snippet: "Exhibitor list" },
];
const findSources = [];
for (const [i, b] of [breakdownMock[0].out, breakdownMock[1].out, breakdownMock[2].out, { ...bs[bs.length - 3], source_queries: ["deep tech startups list"] }, { ...breakdownRaw[2].out, source_queries: ["a", "b", "c", "d", "e", "f"] }].entries()) {
  const qs = (b.source_queries ?? []).slice(0, 5);
  const canned = { "web.search": qs.map((q: string, k: number) => k === 1 ? { kind: "miss", costUsd: 0.001 } : { kind: "hit", data: serp(q, i * 10 + k), costUsd: 0.001 }) };
  G.__canned = plain(canned); G.__calls = [];
  const m = market[i % market.length].out;
  const srcs = await LP.findSources("ws", b, m);
  findSources.push({ b, market: m, canned, out: plain(srcs.map(({ shared, ...s }: any) => s)), calls: plain(G.__calls) });
}

// ---- 5. gatherFrom: directories (with and without a first page, registries), Maps, shared databases.
const page = (n: number, next: string | null, extra: any[] = []) => ({ kind: "hit", costUsd: 0.01, data: { items: [
  { company: `Acme ${n}`, domain: `acme${n}.com`, city: "Austin", region: null, country: "US", phone: null, category: "Legal", profile_url: `https://d.org/${n}`, extra: 1 },
  { company: `Beta ${n}`, domain: "", city: "Denver" },
  { company: `Beta ${n}`, domain: "", city: "Denver" },
  { company: "", domain: `nobody${n}.com` },
  { company: `Gamma ${n}`, domain: `ACME${n}.com` },
  ...extra,
], next, total: 30 } });
const bWho = breakdownMock[0].out;
const gathers: any[] = [
  { b: bWho, s: { id: "a", kind: "directory", name: "Law Directory", url: "https://d.org/list", status: "new" }, o: { pages: 2 }, canned: { "web.list": [page(1, "https://d.org/list?page=2"), page(2, "https://d.org/list?page=3")] } },
  { b: bWho, s: { id: "b", kind: "directory", name: "Law Directory", url: "https://d.org/list", status: "previewed", note: "x", page1: page(0, "https://d.org/list?page=2").data }, o: {}, canned: { "web.list": [page(5, null)] } },
  { b: { ...bWho, who: "" }, s: { id: "c", kind: "directory", name: "SBIR awards", registry: "sbir", url: "https://sbir.gov/a", origin: "https://sbir.gov/0", status: "new" }, o: { pages: "3" }, canned: { "web.list": [page(1, "https://sbir.gov/b", [{ company: "Department of Energy" }, { company: "Robo Inc", domain: "robo.com" }]), { kind: "error", costUsd: 0.002 }] } },
  { b: bWho, s: { id: "d", kind: "directory", name: "X", url: "https://x.org", status: "new" }, o: { pages: "abc" }, canned: {} },
  { b: bWho, s: { id: "e", kind: "directory", name: "X", url: "https://x.org", status: "new" }, o: { pages: 99.6 }, canned: { "web.list": [page(1, "")] } },
  { b: bWho, s: { id: "m", kind: "maps", name: "Maps", query: "dentist", places: ["Austin", "Denver", "Tampa"], status: "new" }, o: {}, canned: { "maps.search": [
    { kind: "hit", costUsd: 0.00015, data: [{ company: "Smile Dental", domain: "smile.com", phone: "+1", address: "1 Main", rating: "4.5", reviews: 20, category: "Dentist" }, { company: "No Site", domain: "", address: "2 Main" }] },
    { kind: "miss", costUsd: 0 },
    { kind: "hit", costUsd: 0.00015, data: [{ company: "Smile Dental", domain: "SMILE.com" }, { company: "No Site", domain: "", address: "3 Main" }] }] } },
  { b: bWho, s: { id: "database", kind: "database", name: "Shared databases", status: "new" }, o: { limit: 5 }, canned: { "companies.find": [{ kind: "hit", costUsd: 0, provider: "p1", data: { rows: [
    { company: "One", domain: "one.com", employees: 50, country: "US", industry: "Legal" }, { company: "Two", domain: "two.com" }, { company: "One again", domain: "ONE.com" }, { company: "Three", domain: "three.com" }] } },
    { kind: "hit", costUsd: 0, provider: "p2", data: { rows: [{ company: "Four", domain: "four.com" }, { company: "Five", domain: "five.com" }, { company: "Six", domain: "six.com" }] } }] } },
  { b: { ...bWho, size_min: 10 }, s: { id: "database", kind: "database", name: "Shared databases", status: "pulled", pulled: 40 }, o: { limit: 2000, offset: 40.4, extra: { size_max: 50, locations: ["Canada"] } }, canned: { "companies.find": [{ kind: "miss", costUsd: 0 }, { kind: "hit", costUsd: 0.5, data: { rows: [{ company: "Z", domain: "z.com" }] } }] } },
  { b: bWho, s: { id: "database", kind: "database", status: "new" }, o: { limit: 0 }, canned: { "companies.find": [{ kind: "hit", costUsd: 0, provider: "p1", data: { rows: [{ company: "A", domain: "a.com" }, { company: "B", domain: "b.com" }] } }] } },
];
for (const g of gathers) {
  G.__canned = plain(g.canned); G.__calls = [];
  const s = plain(g.s);
  const r = await LP.gatherFrom("ws", g.b, s, g.o);
  g.out = plain({ rows: r.rows, usd: r.usd, s, calls: G.__calls });
}

// ---- 6. Steps: the pure helpers.
const lines = [
  [["- one", "2) two", "  * three  ", "", null, "• four", "10. ten", 5, "x".repeat(200)], 6],
  ["1. a\n2. b\n\n- c\n", 8], [null, 3], ["", 3], [["a", "b", "c", "d", "e", "f", "g"], 6], [{ x: 1 }, 3],
].map(([xs, max]) => ({ xs, max, out: LS.lines(xs, max) }));
const sizes = [0, 1, 19, 20, 500, 2000, 2001, 9999, 10000, 50000].map((n) => ({ n, out: LS.sampleSize(n) }));
const criteria = bs.concat([{ industries: [], niche: "Clinics", local: false, size_max: 50, locations: [], pain: "" }]).map((b) => ({ b, out: LS.demoCriteria(b) }));
const fitQ = [
  { b: bWho, c: ["A law firm.", "In the US", "Open."], cols: ["company", "domain"] },
  { b: { who: "Owners" }, c: ["x.."], cols: ["domain"] },
].map((x) => ({ ...x, out: LS.fitQuestion(x.b, x.c, x.cols.map((key) => ({ key }))) }));
const facts = bs.map((b0) => { const b = { ...b0, titles: b0.titles ?? [] }; return { b, out: LS.demoFacts(b) }; });
const specs = [
  { f: { id: "f1", name: "Books online", kind: "yesno", question: "Can they book?" }, keys: ["company", "domain", "books_online", "books_online_2"] },
  { f: { id: "f2", name: "Locations", kind: "band", question: "How many?" }, keys: ["domain"] },
  { f: { id: "f3", name: "Hiring COO", kind: "hiring", question: "Hiring?", roles: ["COO"] }, keys: ["domain"] },
  { f: { id: "f4", name: "!!!", kind: "hiring", question: "Hiring?" }, keys: ["fact"] },
  { f: { id: "f5", name: "A very long fact name that goes on and on and on", kind: "yesno", question: "Q" }, keys: [] },
].map((x) => ({ ...x, out: LS.factSpec(x.f, new Set(x.keys)) }));
const paths = [[true, []], [false, []], [false, ["source"]], [false, ["employees"]], [false, ["source", "employees", "domain"]]]
  .map(([local, keys]) => ({ local, keys, out: LS.pathExpr(local, new Set(keys as string[])) }));
const siteEmail = [["site_contact", true], ["site_contact_2", false]].map(([site, generic]) => ({ site, generic, out: LS.siteEmailConfig(site, generic), usd: LS.siteUsd(generic) }));
const slugs = ["Books online", "  ", "Hiring: VP Sales!", "Ünïcode name", "x".repeat(40)].map((s) => ({ s, out: LS.slug(s) }));

writeFileSync(out, JSON.stringify({ breakdownMock, breakdownRaw, market, registries, notCompany, findSources, gathers, lines, sizes, criteria, fitQ, facts, specs, paths, siteEmail, slugs }, null, 1));
console.log("wrote", out);
