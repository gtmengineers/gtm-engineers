// Node's keyword plan pure logic on fixed inputs, for crates/areas/tests/keyword_plan_vectors.rs: norm, the junk cut,
// the estimate, grouping (draftGroups with a fixed, deterministic judge), the Google Ads Editor file, the push
// operations, the ad checks (checkFormat rsa / ad-group-names, tells), trend12, plainGoogle and the two skill texts.
// Run from .pa-ref (the Node app root): tsx <this> <out.json>
import { writeFileSync } from "node:fs";
const K = await import(process.cwd() + "/pipeline/ads/keyword-plan.ts");
const P = await import(process.cwd() + "/pipeline/ads/push.ts");
const F = await import(process.cwd() + "/pipeline/write/format.ts");
const S = await import(process.cwd() + "/pipeline/write/skills.ts");
const T = await import(process.cwd() + "/pipeline/ads/trend.ts");
const G = await import(process.cwd() + "/pipeline/connections/google-ads.ts");

// A small fixed random source.
let seed = 7;
const rnd = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const pick = <T,>(a: T[]) => a[Math.floor(rnd() * a.length)]!;

const texts = ["Contract Management Software", "contract   management\tsoftware ", "CLM – best tools!!", "Ｆｕｌｌｗｉｄｔｈ ＣＬＭ", "free contract template", "contract manager jobs", "Fernway pricing", "what is a contract?",
  "Software für Verträge", "o'reilly & sons + co.", "e-signature  tool (2025)", "log in to fernway", "contract-lifecycle management", "CERTIFICATION course", "intern pdf", "ﬁle sharing", "x".repeat(3), "naïve café crm", ""];
const norms = texts.map((t) => ({ t, n: K.norm(t), junk: K.JUNK.test(K.norm(t)) }));

const estimates = [0, 1, 3, 8].flatMap((c) => [true, false].map((g) => ({ competitors: c, google: g, usd: K.estimateUsd({ competitors: Array(c).fill("x.com") }, g) })));

// Grouping: the judge answers from the question and the state only, so Rust can answer the same.
const words = ["contract", "management", "software", "clm", "repository", "approval", "workflow", "redline", "clause", "library", "renewal", "tracker", "tracking", "obligation", "legal", "ops",
  "procurement", "vendor", "sales", "nda", "msa", "esignature", "template", "analytics", "ai", "review", "automation", "storage", "search", "audit", "compliance", "policy", "intake", "request", "negotiation"];
const extra = ["best", "for", "small", "business", "enterprise", "tool", "platform", "pricing", "vs", "online", "teams", "companies", "law", "firms", "startups"];
function kws(n: number, brand: string, comps: string[]) {
  const out = new Map<string, any>();
  let guard = 0;
  while (out.size < n && guard++ < n * 20) {
    const len = 2 + Math.floor(rnd() * 4);
    const parts: string[] = [];
    for (let j = 0; j < len; j++) parts.push(rnd() < 0.75 ? pick(words) : pick(extra));
    const r = rnd();
    if (r < 0.06) parts.unshift(brand.toLowerCase());
    else if (r < 0.12 && comps.length) parts.push(pick(comps).split(".")[0]!.replace(/-/g, " "));
    else if (r < 0.15) parts.push("alternative");
    const text = parts.join(" ");
    const k = K.norm(text);
    if (out.has(k)) continue;
    const rr = rnd();
    out.set(k, { k, text, volume: rnd() < 0.1 ? null : Math.floor(rnd() * 5000), low: null, high: null, competition: null, from: ["planner"], bidders: [], pile: "keep",
      rung: rr < 0.5 ? "high_intent" : rr < 0.7 ? "problem" : rr < 0.8 ? "research" : rr < 0.9 ? "competitor" : rr < 0.95 ? "brand" : undefined });
  }
  return [...out.values()];
}
// The fixed judge: for each question, the criteria key at (UTF-16 length of state + question number) mod options;
// mode "odd" answers a missing key on every 3rd question; mode "throw" throws when the state has more than 10 keywords.
const judgeWith = (mode: string) => async (_c: string, state: string, qs: Record<string, any>) => {
  const kwCount = (state.match(/<keyword id=/g) ?? []).length;
  if (mode === "throw" && kwCount > 10) throw new Error("judge down");
  const answers: Record<string, any> = {};
  let n = 0;
  for (const [q, v] of Object.entries(qs)) {
    const keys = Object.keys(v.criteria ?? {});
    if (mode === "odd" && n % 3 === 2) answers[q] = { choice: "g999" };
    else if (keys.length) answers[q] = { choice: keys[(state.length + n) % keys.length] };
    n++;
  }
  return { answers, usd: 0.001, model: "test" };
};
const inputs = (brand: string, comps: string[], country = "United States") => ({ site: `${brand.toLowerCase()}.com`, brand, competitors: comps, seeds: [], country, location: 2840, lang: "en", icp: "Legal ops", sells: "Contract software" });
const groupCases: any[] = [];
for (const [n, mode, brand, comps, country] of [[12, "ok", "Fernway", ["stonehelm.com"], "United States"], [60, "ok", "Fernway", ["stonehelm.com", "iron-clad.io"], "United Kingdom"], [180, "odd", "Acme", ["contractor.com", "docu.com"], "Germany"],
  [400, "ok", "Fernway", ["stonehelm.com"], "India"], [1000, "ok", "Fernway", ["stonehelm.com", "iron-clad.io", "lexa.ai"], "United States"], [90, "throw", "Fernway", ["stonehelm.com"], "Canada"], [3, "ok", "", [], "United States"]] as [number, string, string, string[], string][]) {
  const i = inputs(brand, comps, country);
  const kept = kws(n, brand || "Fernway", comps);
  K.setIo({ ...K.io, judge: judgeWith(mode) } as any);
  const r = await K.draftGroups("co", i, JSON.parse(JSON.stringify(kept)));
  groupCases.push({ mode, inputs: i, kept, out: r });
}
K.setIo(null);

// The Editor file and push operations from a grouped plan with ads, pages and negatives.
const g0 = groupCases[1];
const plan: any = { keywords: g0.kept, campaigns: JSON.parse(JSON.stringify(g0.out.campaigns)), negatives: [{ text: "free", match: "phrase", level: "account", why: "" }, { text: "jobs, \"careers\"", match: "exact", level: g0.out.campaigns[0]?.name ?? "", why: "" },
  { text: "bad!keyword", match: "phrase", level: "account", why: "" }], unplaced: [], spent: [], decided: {} };
const firstGroups = plan.campaigns.flatMap((c: any) => c.adGroups).slice(0, 3);
plan.ads = firstGroups.map((g: any, n: number) => ({ adGroup: g.name, headlines: Array.from({ length: 15 }, (_, k) => `Headline ${n}-${k}`), descriptions: ["One", "Two", "Three", "Four"], path1: n === 1 ? "" : "clm", path2: n === 2 ? "x" : "" }));
plan.pages = { [firstGroups[1]?.name ?? "x"]: { id: "p1", url: "https://lp.fernway.com/a", status: "live" } };
if (plan.campaigns[0]?.adGroups[0]) plan.campaigns[0].adGroups[0].landing = "https://fernway.com/clm";
plan.campaigns[0]?.adGroups[0]?.keywords.push("way too long keyword " + "word ".repeat(10), "has (paren)");
const csv = K.editorCsv(plan, g0.inputs);
const ops = P.operations("1234567890", plan, g0.inputs, { dailyBudget: 25.5, tag: "GTM Engineers 2026-12-18 10:00" });

// Ad checks.
const src = `company: Fernway (fernway.com)\n\n## Ad group: Contract Management\ncampaign: x\n\n## Ad group: CLM Software\ncampaign: x\n\n## Ad group: contract management\n`;
const h15 = Array.from({ length: 15 }, (_, k) => `Headline number ${k}`);
const rsa = [
  { ads: [{ adGroup: "Contract Management", headlines: h15, descriptions: ["a", "b", "c", "d"], path1: "clm", path2: "" }, { adGroup: "clm software", headlines: h15, descriptions: ["a", "b", "c", "d"], path1: "", path2: "" }] },
  { ads: [{ adGroup: "Contract Management", headlines: [...h15.slice(0, 13), "This headline is far too long for Google", "Buy now!"], descriptions: ["x".repeat(91), "b", "c"], path1: "has space", path2: "averyveryverylongpath" }] },
  { ads: [{ adGroup: "CLM Software", headlines: [...h15.slice(0, 14), "headline number 0"], descriptions: ["We delve into URGENT matters — fast", "It's not a tool, it's a partner.", "The result? Wins. Visit https://x.com/!a", "𝐁𝐨𝐥𝐝 SaaS CRM"], path1: "a", path2: "b" }] },
  { notAds: true }, [], null, "text",
];
const namesSrc = `site: https://www.fernway.com/home\n\n### g1 | Search - High intent - US\n- contract software\n### g2 | Search - Problem - US\n- x\n### g3 | x\n`;
const names = [
  { groups: [{ id: "g1", name: "Contract Software", promise: "Find any contract in seconds", landing: "https://fernway.com/clm" }, { id: "g2", name: "contract software", promise: "one two three four five six seven eight nine ten eleven twelve thirteen", landing: "https://other.com/x" }] },
  { groups: [{ id: "g1", name: "", promise: "", landing: "" }, { id: "g2", name: "A name that is far longer than thirty", promise: "", landing: "fernway.com/a" }, { id: "g3", name: "Ok", promise: "", landing: "http://www.fernway.com" }] },
  { groups: "nope" }, {},
];
const checks = [
  ...rsa.map((o) => ({ format: "rsa", o, src, out: F.checkFormat("rsa", o, { kind: "text", text: src }) })),
  ...names.map((o) => ({ format: "ad-group-names", o, src: namesSrc, out: F.checkFormat("ad-group-names", o, { kind: "text", text: namesSrc }) })),
];
const tellTexts = ["Plain words here.", "Let's delve into this tapestry", "A — B", "It's not a tool, it's a partner.", "Not just fast, but cheap", "not because X. Because Y", "The catch? None.", "Wow! https://a.com/!x", "https://a.com/!x only", "𝐁𝐨𝐥𝐝", "Seamlessly unleash synergy"];
const tellsOut = tellTexts.map((t) => ({ t, out: F.tells(t) }));

// trend12.
const MONTHS = ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"];
const trendIn = [
  Array.from({ length: 14 }, (_, k) => ({ year: 2025 + Math.floor(k / 12), month: (k % 12) + 1, search_volume: k * 10 })).reverse(),
  [{ year: 2025, month: 1, search_volume: 5 }, { year: 2025, month: 2, search_volume: null }, { year: 2025, month: 3, search_volume: "7" }, { year: 0, month: 4, search_volume: 1 }, { year: 2025, month: 5, search_volume: "" }, { year: 2025, month: 6, search_volume: 3 }, { year: 2025, month: 7, search_volume: 2 }, { year: 2025, month: 8, search_volume: 1 }],
  Array.from({ length: 6 }, (_, k) => ({ year: 2026, month: 6 - k, search_volume: k })),
  "nope",
];
const trends = trendIn.map((ms) => ({ ms, out: T.trend12(ms, (m: any) => [Number(m?.year), Number(m?.month), m?.search_volume]) ?? null }));
const gTrendIn = [Array.from({ length: 12 }, (_, k) => ({ year: "2026", month: MONTHS[k], monthlySearches: String(100 + k) }))];
const gTrends = gTrendIn.map((ms) => ({ ms, out: T.trend12(ms, (m: any) => [Number(m?.year), MONTHS.indexOf(String(m?.month ?? "")) + 1, m?.monthlySearches]) ?? null }));

const errs = [[401, "x", "", true], [403, "This method is only approved for use with test accounts", "", false], [403, "nope", "USER_PERMISSION_DENIED", false], [400, "y", "CUSTOMER_NOT_ENABLED", false],
  [429, "slow", "", false], [400, "z", "RESOURCE_EXHAUSTED", false], [500, "Something long ".repeat(20), "INTERNAL", false], [403, "d", "DEVELOPER_TOKEN_NOT_APPROVED", false]] as [number, string, string, boolean][];
const plain = errs.map(([s, m, c, r]) => ({ status: s, message: m, code: c, reconnect: r, out: G.plainGoogle(new G.GoogleAdsError(s, m, c, r)) }));

writeFileSync(process.argv[2], JSON.stringify({ norms, estimates, groupCases, plan, inputs: g0.inputs, csv, ops, checks, tells: tellsOut, trends, gTrends, plain,
  skills: { rsa: S.skillText("rsa"), names: S.skillText("ad-group-names") } }, null, 1));
console.log("ok", groupCases.map((g) => `${g.kept.length}:${g.out.campaigns.length}/${g.out.campaigns.flatMap((c: any) => c.adGroups).length}:${g.out.usd}`).join(" "));
