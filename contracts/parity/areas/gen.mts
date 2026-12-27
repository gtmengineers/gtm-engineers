// Writes what Rust's area builders need from the chat-first app (crates/areas/src/b/areas/):
//   <area>.json         { names, base }: the fixtures a company starts from (every data export emptied to its shape,
//                       the product's catalogs, a new company's profile) and the record kinds that may replace them
//                       (pipeline/views/areas.ts fixturesFor, without the company's own records).
//   golden/<area>.json  { demo, cases }: the demo fixtures, and every view, item page, list and data tool answered by the
//                       app's own builders on a new company's fixtures (`empty`) and on the demo's (`demo`), with a fixed
//                       clock and toolkit (version 7, updatedAt "U"). A builder that throws answers { crash: message }.
//   seed-records.sql    the records the side-by-side check seeds (check.mjs `before`): demo data in several areas.
// Run from the app's copy: cd .pa-ref && node node_modules/.bin/tsx <worktree>/contracts/parity/areas/gen.mts
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

// A fixed "now" (LinkedIn's past-due posts read the clock): 21 Dec 2026 12:00 UTC.
const NOW = Date.UTC(2026, 11, 21, 12, 0, 0);
const RealDate = Date;
class FixedDate extends RealDate {
  constructor(...a: unknown[]) { if (a.length === 0) super(NOW); else super(...(a as [string])); }
  static now() { return NOW; }
}
(globalThis as { Date: DateConstructor }).Date = FixedDate as unknown as DateConstructor;

const here = dirname(fileURLToPath(import.meta.url));
const ROOT = join(here, "../../..");
const OUT = join(ROOT, "crates/areas/src/b/areas");

const { AREAS, emptied, dataNames, newCompanyProfile } = await import(join(ROOT, ".pa-ref/pipeline/views/areas.ts"));
type Mod = Record<string, unknown>;

/** fixturesFor without records: the shapes emptied, the product's catalogs, a new company's profile. */
function base(spec: { mod: Mod; extra: Mod; product?: Mod }): Mod {
  const F: Mod = {};
  for (const k of Object.keys(spec.mod)) F[k] = typeof spec.mod[k] === "function" ? spec.mod[k] : emptied(spec.mod[k]);
  Object.assign(F, spec.product ?? {});
  for (const [k, v] of Object.entries(spec.extra)) {
    F[k] = k === "MEDIA_PROFILES" ? Object.fromEntries(Object.entries(v as Mod).map(([a, x]) => [a, newCompanyProfile(x)])) : newCompanyProfile(v);
  }
  return F;
}
const plain = (v: unknown) => JSON.parse(JSON.stringify(v ?? null));

/** The arguments each id is tried with (views: params; things: ids; lists: queries; tools: bodies). */
const VIEW_PARAMS: Record<string, Mod[]> = {
  "abm.work": [{}, { variant: "empty" }, { variant: "huge" }, { variant: "hot" }, { variant: "nope" }, { variant: "accounts" }, { variant: "plan" }, { variant: "setup" }, { variant: "toString" }],
  "abm.candidates": [{}, { variant: "huge" }, { variant: "live" }],
  "outbound.work": [{}, { variant: "empty" }],
  "outbound.replies": [{}, { variant: "huge" }],
  "outbound.records": [{}, { variant: "replied" }],
  "creatives.library": [{}, { group: "Security" }, { stage: "Awareness" }, { proven: "1" }, { group: "AI", stage: "Consideration", proven: "true" }, { proven: "" }],
  "ads.report": [{}, { range: "7" }, { range: "90" }, { range: "5" }, { range: "toString" }],
};
const THING_IDS: Record<string, string[]> = {
  "abm.play": ["", "w1", "w3", "w5", "w6", "nope"],
  "abm.group": ["", "brightwell", "harbor", "nope"],
  "outbound.campaign": ["", "carriers-q1", "legal-q1", "hiring", "nope"],
  "outbound.person": ["x"],
  "linkedin.post": ["soc2", "soc2-tofix", "carousel", "marcus", "poll", "page", "nope", "p1", "toString"],
  "pr.journalist": ["", "j1", "j2", "j3", "j4", "j5", "j6", "j7", "j8", "nope"],
  "ads.campaign": ["", "c1", "c2", "c3", "c4", "nope"],
  "ads.metaSet": ["meta1", "meta2", "meta3", "meta9", "x"],
};
const LIST_QS: Record<string, Mod[]> = {
  "abm.list.accounts": [{}, { params: { tier: "1" } }, { params: { tier: "2" } }, { params: { tier: "x" } }],
  "abm.list.group": [{}, { params: { account: "harbor" } }, { params: { account: "nope" } }],
  "outbound.leads": [{}, { cursor: "50" }, { params: { mode: "running" } }, { params: { mode: "held" } }, { params: { mode: "ai" } }, { params: { mode: "errors" } }, { params: { mode: "notrun" } }, { params: { mode: "empty" } }, { params: { total: "9" } }],
  "outbound.list": [{}, { params: { id: "legal-q1" } }, { params: { id: "hiring-dec" } }, { params: { id: "webinar" } }, { params: { id: "carriers" } }, { params: { id: "nope" } }, { cursor: "10", params: { id: "legal-q1" } }],
  "outbound.accountsTable": [{}, { cursor: "5" }],
  "outbound.people": [{}, { cursor: "20" }],
  "outbound.savedColumn": [{}, { params: { id: "s2" } }],
  "outbound.recipe": [{}, { params: { id: "rc2" } }],
};
const TOOL_BODIES: Record<string, unknown[]> = {
  "abm.tool.group": [{ account: "Acme" }, {}],
  "abm.tool.research": [{ account: "acme.com" }, {}],
  "abm.tool.visits": [{}],
  "outbound.tool.people": [{ role: "Head of Legal", domain: "https://acme.com" }, { role: "GC" }, {}],
  "outbound.tool.email": [{ name: "Ann Lee", domain: "acme.com" }, { name: "Bo" }],
  "outbound.tool.company": [{ domain: "http://x.io" }, {}],
  "outbound.tool.tech": [{ domain: "x.io" }],
  "outbound.tool.hiring": [{ role: "Legal ops" }, {}],
  "outbound.tool.research": [{ q: "In-house legal?" }, {}],
  "outbound.tool.engagers": [{}],
  "outbound.tool.maps": [{ what: "Dentists", cities: "Austin, Dallas,Houston" }, { what: "Cafes", cities: "Boston" }],
  "outbound.tool.lookalikes": [{}],
  "linkedin.postSearch": [{ topic: "AI" }, {}],
  "creatives.tool.adlib": [{ q: "security" }],
  "creatives.tool.resize": [{ pic: "p1" }],
  "pr.tool.news": [{ q: "contracts" }],
  "ads.tool.ideas": [{ seed: "clm" }],
  "ads.tool.bids": [{ site: "ironclad.com" }, { site: "nope" }],
  "ads.tool.volume": [{ kws: "a, b,c,d,e" }, {}],
};

const tk = {
  page: (s: unknown, rows: unknown[] = [], nextCursor: string | null = null) => ({ version: 7, summary: s, rows, nextCursor, updatedAt: "U" }),
  pageOf: (s: unknown, all: unknown[], q?: { cursor?: string | null }) => { const from = Number(q?.cursor ?? 0) || 0; return { version: 7, summary: s, rows: all.slice(from, from + 50), nextCursor: from + 50 < all.length ? String(from + 50) : null, updatedAt: "U" }; },
  changed: () => {},
};
const run = (f: () => unknown) => { try { return plain(f()); } catch (e) { return { crash: (e as Error).message }; } };

mkdirSync(join(OUT, "golden"), { recursive: true });
for (const spec of AREAS) {
  const F = base(spec);
  const names = [...dataNames(spec.mod), ...Object.keys(spec.extra)];
  writeFileSync(join(OUT, `${spec.area}.json`), `${JSON.stringify({ names, base: plain(F) })}\n`);

  const demoF = { ...spec.mod, ...spec.extra };
  const cases: unknown[] = [];
  const defs = { empty: spec.build(F as never, tk), demo: spec.build(demoF as never, tk) };
  for (const kind of ["views", "things", "lists", "actions"] as const) {
    for (const id of Object.keys(defs.demo[kind] ?? {})) {
      if (kind === "actions" && !spec.tools?.test(id)) continue;
      const args: unknown[] = kind === "views" ? (VIEW_PARAMS[id] ?? [{}]) : kind === "things" ? (THING_IDS[id] ?? [""]) : kind === "lists" ? (LIST_QS[id] ?? [{}]) : (TOOL_BODIES[id] ?? [{}]);
      for (const arg of args) {
        // Each side builds afresh (a builder may keep state, as PR's dismissed ideas).
        const empty = run(() => (spec.build(F as never, tk)[kind] as Record<string, (x: unknown) => unknown>)[id]!(arg));
        const demo = run(() => (spec.build(demoF as never, tk)[kind] as Record<string, (x: unknown) => unknown>)[id]!(arg));
        cases.push({ kind, id, arg, empty, demo });
      }
    }
  }
  writeFileSync(join(OUT, "golden", `${spec.area}.json`), `${JSON.stringify({ now: NOW, demo: plain(demoF), cases })}\n`);
  console.log(spec.area, names.length, "names,", cases.length, "cases");
}

/* ------------------------------------------------------------------ records for the side-by-side check */

const byArea = Object.fromEntries(AREAS.map((s: { area: string; mod: Mod; extra: Mod }) => [s.area, { ...s.mod, ...s.extra }]));
const q = (s: string) => `'${s.replaceAll("'", "''")}'`;
/** One export → its records (areas.ts toRecords). */
function recs(area: string, name: string, v: unknown): string[] {
  const kind = `${area}.${name}`;
  if (!Array.isArray(v)) return [`(${q(area)}, ${q(kind)}, '=', ${q(JSON.stringify({ value: v }))}::jsonb, 0)`];
  const ids = v.map((x, i) => (x && typeof x === "object" && "id" in x && (typeof x.id === "string" || typeof x.id === "number") ? String(x.id) : `#${i}`));
  const unique = new Set(ids).size === ids.length;
  return v.map((x, i) => `(${q(area)}, ${q(kind)}, ${q(unique ? ids[i]! : `#${i}`)}, ${q(JSON.stringify({ value: x }))}::jsonb, ${i})`);
}
const pick = (area: string, name: string, f: (v: never) => unknown = (v) => v) => recs(area, name, f(byArea[area][name] as never));
const rows = [
  // ABM: some accounts (one of each tier), their people, signals, plays, spend, engagement weeks.
  ...pick("abm", "ACCOUNTS", (v: unknown[]) => v.slice(0, 9)), ...pick("abm", "PEOPLE"), ...pick("abm", "SIGNALS", (v: unknown[]) => v.slice(0, 4)),
  ...pick("abm", "WHAT_WORKED"), ...pick("abm", "SPEND_ROWS"), ...pick("abm", "ENGAGEMENT", (v: unknown[]) => v.slice(-3)), ...pick("abm", "ABM_WORK"), ...pick("abm", "ICPS"),
  ...pick("abm", "ABM_CONNECTIONS"), ...pick("abm", "CANDS", (v: unknown[]) => v.slice(0, 5)),
  // Outbound: leads, lists, a play, drafts, results, the saved plan.
  ...pick("outbound", "LEADS", (v: unknown[]) => v.slice(0, 20)), ...pick("outbound", "LISTS"), ...pick("outbound", "MY_PLAYS"), ...pick("outbound", "DRAFTS", (v: unknown[]) => v.slice(0, 5)),
  ...pick("outbound", "RESULTS"), ...pick("outbound", "MEETINGS"), ...pick("outbound", "REPLIES"), ...pick("outbound", "SAVED"), ...pick("outbound", "RECIPES"), ...pick("outbound", "OB_WORK"),
  ...pick("outbound", "ACCOUNTS"),
  // Media agents.
  ...pick("linkedin", "WEEK"), ...pick("linkedin", "RESULTS"), ...pick("linkedin", "TRENDS"), ...pick("linkedin", "WORK"), ...pick("linkedin", "WHO_NAME"),
  ...recs("linkedin", "POST_TEXT", { p1: "My own post", soc2: "Ours" }),
  ...pick("newsletter", "NL"), ...pick("newsletter", "SENT"), ...pick("newsletter", "MONTHS"), ...pick("newsletter", "PLAN_ITEMS"), ...pick("newsletter", "SEGMENTS"),
  ...pick("creatives", "APPROVED"), ...pick("creatives", "SWIPES", (v: unknown[]) => v.slice(0, 3)), ...pick("creatives", "CLIPS"),
  ...pick("pr", "JOURNALISTS"), ...pick("pr", "PITCHES"), ...pick("pr", "PITCH"), ...pick("pr", "COVERAGE", (v: unknown[]) => v.slice(0, 3)), ...pick("pr", "IDEAS"), ...recs("pr", "DISMISSED", ["i2"]),
  ...pick("ads", "CAMPAIGNS"), ...pick("ads", "META_ADS"), ...pick("ads", "META_WEEKS"), ...pick("ads", "CHANGES"), ...pick("ads", "IDEAS"), ...pick("ads", "PLAN"), ...pick("ads", "FORECAST"),
];
writeFileSync(join(here, "seed-records.sql"), `-- Written by gen.mts: demo records in several areas for one company (c); check.mjs runs it for each company before the presses.\ninsert into wh.records (company_id, area, kind, key, doc, sort) select c, x.* from (values\n  ${rows.join(",\n  ")}\n) as x(area, kind, key, doc, sort);\n`);
console.log("seed records:", rows.length);
