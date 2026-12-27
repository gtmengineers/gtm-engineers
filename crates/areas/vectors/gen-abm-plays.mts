// Golden vectors for the Rust port of ABM plays, programs, assets and visitor-ID products:
// lib/abm-program.ts, pipeline/abm/play-model.ts, plays.ts (checkDraft, splitSubject, compose), assets.ts (checkAsset),
// pages.ts (pickProof), providers/{rb2b,hubspot,generic}.ts (parse) and util.ts (seal, opened in Rust).
// Usage, from the Node app root (.pa-ref; empty HOME; ABM_SECRET_KEY is a made-up test value): ABM_SECRET_KEY=vector-key tsx gen-abm-plays.mts out.json
import { writeFileSync } from "node:fs";
const L = process.cwd() + "/lib";
const P = process.cwd() + "/pipeline/abm";
const G = await import(`${L}/abm-program.ts`);
const M = await import(`${P}/play-model.ts`);
const PL = await import(`${P}/plays.ts`);
const AS = await import(`${P}/assets.ts`);
const PG = await import(`${P}/pages.ts`);
const RB = await import(`${P}/providers/rb2b.ts`);
const HS = await import(`${P}/providers/hubspot.ts`);
const GE = await import(`${P}/providers/generic.ts`);
const U = await import(`${P}/util.ts`);

const clone = <T,>(x: T): T => JSON.parse(JSON.stringify(x));
const out: any = {};

// ---- programs --------------------------------------------------------------------------------------------------------
const people = [
  { id: "p1", name: "Dana Lee", role: "Champion", title: "VP Legal" },
  { id: "p2", name: "Sam Roe", role: "Economic buyer", title: "CFO" },
  { id: "p3", name: "Ira Moss", role: "Technical", title: "CTO", dnc: true },
  { id: "p4", name: "Kim Park", role: "User", title: "Counsel", left: true },
  { id: "p5", name: "Lou Chen", role: null, title: "Analyst", replied: true },
];
const accounts = [
  { name: "Acme", industry: "Logistics", employees: 1200, signals: ["visit high /pricing", "hiring Head of Legal Ops"] },
  { name: "Globex", industry: "", employees: null, signals: [] },
  { name: "Initech", industry: "Fintech", employees: 40, signals: ["funding"] },
];
out.plans = [];
for (const t of G.TEMPLATES) for (const a of accounts) for (const ppl of [people, people.slice(0, 1), []]) for (const offer of ["", "Contract review"]) {
  out.plans.push({ template: t.key, account: a, people: ppl, owner: "rep@fernway.com", offer, plan: clone(G.buildPlan(t.key, a, ppl, "rep@fernway.com", offer)) });
}
const start = Date.parse("2026-11-02T10:00:00.000Z");
out.weeks = [0, 1, 6, 7, 8, 13, 20, 55, 60, 70].map((d) => {
  const now = start + d * 864e5;
  return { now, week: G.programWeek(start, now), chips: ["draft", "approved", "paused", "ended"].map((state) => G.programChip({ template: "tier1", state, startAt: new Date(start).toISOString(), weeks: 8 }, now)) };
});
out.touchDates = [[0, 0], [1, 3], [7, 6]].map(([w, d]) => ({ week: w, day: d, at: G.touchDate(start, w!, d!) }));
out.coverage = [[], ["p1"], ["p1", "p2"], ["p1", "p2", "p3", "p4", "p5"]].map((e) => ({ engaged: e, people, check: G.coverageCheck(people, new Set(e)) }));
out.coverage.push({ engaged: [], people: [], check: G.coverageCheck([], new Set()) });
out.exits = [];
for (const hasDeal of [true, false]) for (const replied of [true, false]) for (const stage of ["unknown", "aware", "engaged", "opportunity"]) out.exits.push({ hasDeal, replied, stage, exit: G.proposeExit({ hasDeal, replied, stage }) });

// ---- play model --------------------------------------------------------------------------------------------------------
const strip = (v: any): any => Array.isArray(v) ? v.map(strip) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).filter(([k]) => k !== "id").map(([k, x]) => [k, strip(x)])) : v;
const tpls = M.templates();
out.templates = strip(clone(tpls));
out.texts = tpls.map((t: any) => ({ key: t.key, trigger: M.triggerText(t.spec.trigger), filter: M.filterText(t.spec.accounts), people: M.peopleText(t.spec.people), stop: M.stopText(t.spec.stop), steps: t.spec.steps.map((s: any) => M.stepText(s)) }));
const specs: any[] = [
  ...tpls.map((t: any) => t.spec),
  {},
  null,
  { trigger: { type: "score", score: "75" }, accounts: { tiers: [1, 2, 9], stages: ["aware", "bogus"], segment: "fit", owner: "  Rep@X.com " }, steps: [{ id: "a1", type: "email", angle: "x".repeat(900) }, { id: "a2", type: "wait", days: 400 }, { id: "a3", type: "nope" }] },
  { trigger: { type: "visits", visits: 3, days: 0 }, people: { roles: ["Champion", "Bogus"], max: 12, routes: [{ role: "Champion", steps: [{ id: "r1", type: "linkedin" }] }] }, steps: [{ id: "b1", type: "if", cond: "replied", then: [{ id: "b2", type: "alert" }], else: [{ id: "b3", type: "email" }] }] },
  { trigger: { type: "ad" }, steps: Array.from({ length: 25 }, (_, i) => ({ id: `c${i}`, type: "wait", days: i })) , stop: { reply: false }, guard: { reentryDays: "7", weeklyCap: -1, customers: 0 } },
  { trigger: { type: "manual" }, steps: [] },
];
out.validate = specs.map((s) => { try { return { input: clone(s), ok: strip(clone(M.validateSpec(clone(s)))) }; } catch (e) { return { input: clone(s), err: (e as Error).message }; } });
const base = tpls[0].spec;
out.assist = ["add a wait of 3 days", "remove the last step", "only tier 1", "stop on meeting", "add an alert to the owner", "make it 2 people", "send a linkedin connect first", "nonsense words here", "", "wait 10 days then email"].map((text) => {
  const r = M.assistEdit(clone(base), text);
  return { spec: strip(clone(base)), text, out: r ? { spec: strip(clone(r.spec)), said: r.said } : null };
});
out.matches = [];
for (const f of [{ tiers: [], stages: [], segment: "", owner: "" }, { tiers: [1], stages: ["engaged"], segment: "fit", owner: "rep@x.com" }]) for (const a of [{ tier: 1, stage: "engaged", segment: "fit", owner: "rep@x.com" }, { tier: 2, stage: "aware", segment: null, owner: null }, { tier: null, stage: "unknown" }]) out.matches.push({ f, a, r: M.accountMatches(f, a) });
out.fires = [];
const trig = [{ type: "score", score: 60 }, { type: "visits", visits: 2, days: 7, path: "pricing" }, { type: "ad" }, { type: "people", people: 3 }, { type: "job_change" }, { type: "enters", stage: "engaged" }, { type: "form" }, { type: "news" }, { type: "new_person" }, { type: "manual" }];
const sigs = [{ kind: "visit_high", detail: { path: "/pricing" } }, { kind: "visit", detail: { path: "/blog" } }, { kind: "ad_click", detail: {} }, { kind: "multi_person", detail: {}, people7d: 4 }, { kind: "job_change", detail: {} }, { kind: "stage", detail: { to: "engaged" } }, { kind: "form", detail: {} }, { kind: "news", detail: {} }, { kind: "new_person", detail: {} }];
for (const t of trig) for (const s of sigs) out.fires.push({ t, s, r: M.signalFires(t, s) });

// ---- drafts and assets -----------------------------------------------------------------------------------------------
const brain = { company: "Fernway", site: "fernway.com", offerings: ["Contract review"], facts: ["Reviews contracts in 2 minutes", "Used by 40 teams"], proof: [{ fact: "Helix cut review time by 50%", type: "case study" }] };
const noProof = { ...brain, proof: [] };
out.drafts = [
  ["Pricing", "Hi Dana, Helix cut review time by 50%. Worth a chat?", "dana@acme.com", brain],
  ["", "Saw 3 new roles — and 12% growth.", null, brain],
  ["Hello", "[Add a customer result here] then 40 teams.", "x@y.com", noProof],
  ["Long", Array.from({ length: 130 }, (_, i) => `w${i}`).join(" "), "x@y.com", brain],
  ["Nums", "We did 2, 2.5, 1,000 and 99% plus 50%.", "x@y.com", brain],
].map(([s, b, to, br]) => ({ subject: s, body: b, to, brain: br, flags: PL.checkDraft(s as string, b as string, to as string | null, br as any) }));
out.subjects = ["Subject: Hello there\n\nBody here", "```\nSubject:   Hi  \n\n\nBody\n```", "no subject line\nbody", "SUBJECT: " + "x".repeat(250) + "\nbody", "Subject: only"].map((raw) => ({ raw, ...PL.splitSubject(raw) }));
out.compose = [["Body text  ", "Rep Name", "Dana"], ["  x", "", ""]].map(([b, o, f]) => ({ body: b, owner: o, first: f, out: PL.compose(b!, o!, f!) }));
const abrain = { company: "Fernway", site: "", offerings: [], buyers: "", facts: ["2 minutes"], voice: "", competitors: ["ironclad.com", "www.lx.io", "spot-draft.com"],
  proof: [{ id: "pf1", fact: "Helix saved 30 hours", type: "case study", topics: ["Logistics"], source: "helix.pdf" }, { id: "pf2", fact: "Loved it", type: "quote", topics: [], source: "" }, { id: "pf3", fact: "9 of 10 teams", type: "number", topics: ["Fintech"], source: "" }, { id: "pf4", fact: "Award", type: "award", topics: ["Logistics"], source: "" }] };
const blocks = (t: string) => [{ id: "b1", kind: "h1", text: "Title" }, { id: "b2", kind: "p", text: t }, { id: "b3", kind: "p", text: "Ironclad 77", source: "Brain" }];
out.assets = [
  { blocks: blocks("We beat Ironclad by 30 hours and 45%."), proofId: "pf1", competitorOk: false },
  { blocks: blocks("We beat Ironclad by 30 hours."), proofId: "pf1", competitorOk: true },
  { blocks: blocks("Plain — words."), proofId: null, competitorOk: false },
  { blocks: blocks("Spotdraft and lx and 2 minutes"), proofId: "gone", competitorOk: false },
].map((a) => ({ asset: a, brain: abrain, flags: AS.checkAsset(a, abrain) }));
out.proof = ["Logistics", "fintech", "", "Retail"].map((ind) => ({ industry: ind, proof: abrain.proof, pick: PG.pickProof(abrain.proof, ind)?.id ?? null }));

// ---- visitor-ID webhooks -------------------------------------------------------------------------------------------------
out.parse = [
  ["rb2b", { Website: "acme.com", "Company Name": "Acme", "Captured URL": "https://you.com/pricing", "Seen At": "2026-11-02T10:00:00Z", Email: "x@acme.com" }],
  ["rb2b", [{ website: "b.com", company_name: "B", captured_url: "", seen_at: "2026-11-02T10:00:00.123Z" }, { Website: null, "Seen At": "2026-11-02T10:00:00Z" }]],
  ["hubspot", { properties: { domain: "acme.com", name: "Acme", hs_analytics_last_visit_timestamp: "2026-11-01T08:00:00Z", hs_analytics_last_url: "https://you.com/demo" } }],
  ["hubspot", [{ website: "c.com", at: "2026-10-01", url: "/x" }, { occurredAt: "2026-11-05T00:00:00Z", properties: { domain: "d.com" } }]],
  ["generic", { visits: [{ domain: "e.com", url: "https://you.com/a", at: "2026-11-02T10:00:00Z", visitor: 42 }, { company_domain: "f.com", page: "/b", seen_at: "2026-11-02T11:00:00Z", company: "F" }] }],
  ["generic", [{ website: "g.com", timestamp: "2026-11-03T00:00:00Z" }, { name: "no domain", at: "2026-11-03T00:00:00Z" }]],
].map(([p, body]) => ({ provider: p, body, found: ({ rb2b: RB.rb2b, hubspot: HS.hubspot, generic: GE.generic } as any)[p as string].parse(body) }));
out.sealed = [{ hookToken: "abc", apiKey: "k-1" }, { a: [1, 2, { b: "ü" }] }].map((v) => ({ value: v, sealed: U.seal(v) }));

writeFileSync(process.argv[2]!, JSON.stringify(out, null, 1));
process.exit(0);
