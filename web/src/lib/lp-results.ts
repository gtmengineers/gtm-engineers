// Results per version of a landing page. Pure: the server builds it from one aggregated query
// (pipeline/abm-lp/results.ts), the demo builds it from generated rows, tests feed fixtures. No invented lift:
//   • lift = a version's form-fill rate against ITS OWN holdout (visitors who matched it but were kept on the base
//     page); the headline card pools every version against every held-out visitor. Visitors who matched nothing are
//     not a control (they are a different audience), so they never enter the lift.
//   • confidence = a two-sided two-proportion z-test. Below the minimum sample (MIN_VISITORS on each side and
//     MIN_FILLS form fills between them) the answer is "Too early", never a number.
//   • the crown goes to the leading version only when its lift is "Likely real".
export type Range = 7 | 30 | 90;
export const RANGES: Range[] = [7, 30, 90];
export const MIN_VISITORS = 100;
export const MIN_FILLS = 10;
/** Confidence (%) at or above which a difference is called "Likely real". */
export const SURE = 95;
/** Confidence (%) at or above which it is "Leaning". */
export const LEAN = 80;

// ---- the test --------------------------------------------------------------------------------------------------------------
/** Standard normal CDF (Abramowitz & Stegun 7.1.26 erf, |error| < 1.5e-7). */
export function normCdf(z: number): number {
  const x = Math.abs(z) / Math.SQRT2, t = 1 / (1 + 0.3275911 * x);
  const erf = 1 - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * Math.exp(-x * x);
  return z >= 0 ? (1 + erf) / 2 : (1 - erf) / 2;
}
export type TwoProp = { p1: number; p2: number; diff: number; rel: number | null; z: number; p: number; confidence: number };
/** Two-proportion z-test (pooled), two-sided. c = conversions, n = visitors; arm 1 = version, arm 2 = control. */
export function twoProportion(c1: number, n1: number, c2: number, n2: number): TwoProp {
  const p1 = n1 ? c1 / n1 : 0, p2 = n2 ? c2 / n2 : 0, diff = p1 - p2;
  const pool = n1 + n2 ? (c1 + c2) / (n1 + n2) : 0;
  const se = Math.sqrt(pool * (1 - pool) * ((n1 ? 1 / n1 : 0) + (n2 ? 1 / n2 : 0)));
  const z = se > 0 ? diff / se : 0;
  const p = se > 0 ? 2 * (1 - normCdf(Math.abs(z))) : 1;
  return { p1, p2, diff, rel: p2 > 0 ? diff / p2 : null, z, p, confidence: Math.max(0, Math.min(100, (1 - p) * 100)) };
}

export type Verdict = {
  label: "Too early" | "Likely real" | "Likely worse" | "Leaning better" | "Leaning worse" | "No clear difference";
  tone: "good" | "bad" | "warn" | "mute";
  /** Percentage points (version rate − control rate). Null when too early. */
  pts: number | null;
  /** Relative lift (0.42 = +42%). Null when too early or the control has no fills. */
  rel: number | null;
  /** 0–100, rounded. Null when too early. */
  confidence: number | null;
  /** Extra form fills the version brought, at the control's rate. Null when too early. */
  incremental: number | null;
  sure: boolean;
  /** Plain words for the hover. */
  why: string;
  version: { visitors: number; fills: number }; control: { visitors: number; fills: number };
};
const pct = (x: number, d = 1) => `${(x * 100).toFixed(d)}%`;
/** The verdict for a version (treat) against its control (the holdout). */
export function verdict(treat: { visitors: number; fills: number }, control: { visitors: number; fills: number }): Verdict {
  const base = { version: treat, control };
  const short: string[] = [];
  if (treat.visitors < MIN_VISITORS) short.push(`${MIN_VISITORS - treat.visitors} more visitors on the version`);
  if (control.visitors < MIN_VISITORS) short.push(`${MIN_VISITORS - control.visitors} more held-out visitors`);
  if (treat.fills + control.fills < MIN_FILLS) short.push(`${MIN_FILLS - treat.fills - control.fills} more form fills`);
  if (short.length) return { ...base, label: "Too early", tone: "mute", pts: null, rel: null, confidence: null, incremental: null, sure: false,
    why: `Needs ${MIN_VISITORS} visitors on each side and ${MIN_FILLS} form fills before calling it. Still needs ${short.join(", ")}.` };
  const t = twoProportion(treat.fills, treat.visitors, control.fills, control.visitors);
  // Never "100%": a test can't be certain; above 99 it reads ">99%".
  const conf = Math.min(99, Math.round(t.confidence));
  const up = t.diff > 0;
  const sure = t.confidence >= SURE && t.diff !== 0;
  const label: Verdict["label"] = sure ? (up ? "Likely real" : "Likely worse") : t.confidence >= LEAN && t.diff !== 0 ? (up ? "Leaning better" : "Leaning worse") : "No clear difference";
  const tone: Verdict["tone"] = sure ? (up ? "good" : "bad") : label.startsWith("Leaning") ? "warn" : "mute";
  return { ...base, label, tone, pts: t.diff * 100, rel: t.rel, confidence: conf, sure, incremental: Math.round(treat.fills - treat.visitors * t.p2),
    why: `${pct(t.p1)} of ${treat.visitors.toLocaleString("en-US")} visitors vs ${pct(t.p2)} of ${control.visitors.toLocaleString("en-US")} held out on the base page · ${conf}% confidence (two-proportion test)` };
}

// ---- the screen's data ---------------------------------------------------------------------------------------------------------
/** One aggregated row, as the query (or the demo) returns it. version_id: base | <version id> | company:<account id>. */
export type AggRow = { version_id: string; holdout: boolean; would_be: string | null; visitors: number; views: number; fills: number };
/** One company that viewed or filled the form. events: [unix seconds, kind, version id], newest first. */
export type CompanyAgg = { account_id: string; first_view: string | null; last_at: string; views: number; fills: number; version_id: string; events: [number, string, string][] };
export type DealAgg = { domain: string; amount: number; currency: string | null };
export type VersionMeta = { id: string; name: string; letter: string; color: string; status: "draft" | "ready" };
export type AccountMeta = { id: string; name: string; domain?: string; logo?: string };

export type ResultRow = {
  id: string; name: string; letter: string; color: string; kind: "base" | "audience" | "company";
  visitors: number; views: number; fills: number; rate: number | null;
  /** Audience versions: their held-out visitors and the verdict against them. */
  control?: { visitors: number; fills: number; rate: number | null }; lift?: Verdict;
};
export type CompanyRow = { id: string; name: string; domain?: string; logo?: string; versionId: string; versionName: string; color: string; firstView: string | null; lastAt: string; views: number; booked: boolean; events: { at: string; kind: "view" | "form"; version: string }[] };
export type PageResults = {
  range: Range; from: string; to: string; holdout: number;
  totals: { visitors: number; views: number; fills: number; rate: number | null };
  /** Every audience version against every held-out visitor. Null when no version has run. */
  lift: Verdict | null;
  companies: { engaged: number; targets: number };
  /** Deals in the CRM at the page's target companies (warehouse), when there are any. */
  pipeline: { engaged: number; rest: number; currency: string; perEngaged: number; perRest: number; ratio: number | null; deals: number } | null;
  rows: ResultRow[]; leader: string | null; companyRows: CompanyRow[]; demo?: boolean; computedAt: string;
};

export const BASE_META = { id: "base", name: "Base", letter: "B", color: "#8a8a99" };
export const COMPANY_META = { name: "Company pages", letter: "C", color: "#7c3aed" };
const rate = (f: number, v: number) => (v > 0 ? f / v : null);

export function buildResults(i: {
  range: Range; now?: Date; holdout: number; versions: VersionMeta[]; rows: AggRow[]; totalVisitors: number;
  companies: CompanyAgg[]; accounts: AccountMeta[]; deals?: DealAgg[]; demo?: boolean;
}): PageResults {
  const now = i.now ?? new Date();
  const from = new Date(now.getTime() - i.range * 86_400_000);
  const sum = (f: (r: AggRow) => boolean) => i.rows.filter(f).reduce((a, r) => ({ visitors: a.visitors + r.visitors, views: a.views + r.views, fills: a.fills + r.fills }), { visitors: 0, views: 0, fills: 0 });
  const isVersion = (id: string) => id !== "base" && !id.startsWith("company:");
  const rows: ResultRow[] = [];
  const known = new Set(i.versions.map((v) => v.id));
  for (const v of i.versions) {
    const t = sum((r) => r.version_id === v.id && !r.holdout);
    const c = sum((r) => r.holdout && r.would_be === v.id);
    if (v.status !== "ready" && !t.views && !c.views) continue;
    rows.push({ id: v.id, name: v.name, letter: v.letter, color: v.color, kind: "audience", ...t, rate: rate(t.fills, t.visitors),
      control: { visitors: c.visitors, fills: c.fills, rate: rate(c.fills, c.visitors) }, lift: verdict(t, c) });
  }
  // Rows for versions since deleted still count in the totals, but get no row of their own.
  const comp = sum((r) => r.version_id.startsWith("company:"));
  if (comp.views || comp.fills) rows.push({ id: "company", ...COMPANY_META, kind: "company", ...comp, rate: rate(comp.fills, comp.visitors) });
  const b = sum((r) => r.version_id === "base");
  rows.push({ ...BASE_META, kind: "base", ...b, rate: rate(b.fills, b.visitors) });

  const all = sum(() => true);
  const pooledT = sum((r) => isVersion(r.version_id) && known.has(r.version_id) && !r.holdout);
  const pooledC = sum((r) => r.holdout);
  const lift = pooledT.views || pooledC.views ? verdict(pooledT, pooledC) : null;

  // Leader: the audience version with the best rate; crowned only when its lift is "Likely real".
  const cand = rows.filter((r) => r.kind === "audience" && r.rate != null && r.lift?.sure && (r.lift.pts ?? 0) > 0).sort((a, b) => (b.rate ?? 0) - (a.rate ?? 0));
  const best = rows.filter((r) => r.kind === "audience" && r.rate != null).sort((a, b) => (b.rate ?? 0) - (a.rate ?? 0))[0];
  const leader = best && cand[0]?.id === best.id ? best.id : null;

  const acc = new Map(i.accounts.map((a) => [a.id, a]));
  const vname = (id: string) => (id === "base" ? BASE_META.name : id.startsWith("company:") ? "Company page" : i.versions.find((v) => v.id === id)?.name ?? "Earlier version");
  const vcolor = (id: string) => (id === "base" ? BASE_META.color : id.startsWith("company:") ? COMPANY_META.color : i.versions.find((v) => v.id === id)?.color ?? BASE_META.color);
  const companyRows: CompanyRow[] = i.companies.filter((c) => acc.has(c.account_id)).map((c) => {
    const a = acc.get(c.account_id)!;
    return { id: a.id, name: a.name, domain: a.domain, logo: a.logo, versionId: c.version_id, versionName: vname(c.version_id), color: vcolor(c.version_id), firstView: c.first_view, lastAt: c.last_at, views: c.views, booked: c.fills > 0,
      events: (c.events ?? []).map(([t, k, v]) => ({ at: new Date(t * 1000).toISOString(), kind: k === "form" ? "form" as const : "view" as const, version: vname(v) })) };
  });

  let pipeline: PageResults["pipeline"] = null;
  if (i.deals?.length) {
    const engaged = new Set(companyRows.map((c) => (c.domain ?? "").toLowerCase()).filter(Boolean));
    // One currency: the most common one (deals in other currencies are left out, never converted).
    const cur = mostCommon(i.deals.map((d) => (d.currency ?? "").toUpperCase()));
    const ds = i.deals.filter((d) => (d.currency ?? "").toUpperCase() === cur);
    const e = ds.filter((d) => engaged.has(d.domain.toLowerCase())).reduce((s, d) => s + d.amount, 0);
    const r = ds.filter((d) => !engaged.has(d.domain.toLowerCase())).reduce((s, d) => s + d.amount, 0);
    const restN = Math.max(0, i.accounts.length - engaged.size);
    const perE = engaged.size ? e / engaged.size : 0, perR = restN ? r / restN : 0;
    if (e > 0 || r > 0) pipeline = { engaged: e, rest: r, currency: cur, perEngaged: perE, perRest: perR, ratio: perR > 0 && perE > 0 ? perE / perR : null, deals: ds.length };
  }

  return {
    range: i.range, from: from.toISOString(), to: now.toISOString(), holdout: i.holdout,
    totals: { visitors: i.totalVisitors, views: all.views, fills: all.fills, rate: rate(all.fills, i.totalVisitors) },
    lift, companies: { engaged: companyRows.length, targets: i.accounts.length }, pipeline, rows, leader, companyRows,
    ...(i.demo ? { demo: true } : {}), computedAt: now.toISOString(),
  };
}
function mostCommon(xs: string[]): string {
  const m = new Map<string, number>(); for (const x of xs) m.set(x, (m.get(x) ?? 0) + 1);
  return [...m.entries()].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "";
}

// ---- demo (the Fernway sample) ------------------------------------------------------------------------------------------------
/** Seeded random, same numbers every time. */
function rng(seed: number) { let s = seed >>> 0 || 1; return () => { s = Math.imul(s ^ (s >>> 15), 0x2c1b3c6d) + 0x6d2b79f5 >>> 0; s ^= s >>> 13; return (s >>> 0) / 4294967296; }; }
const DEMO_ARMS: { version: string; holdout: boolean; wouldBe: string | null; perDay: number; rate: number }[] = [
  { version: "v_mfg", holdout: false, wouldBe: null, perDay: 27, rate: 0.097 },
  { version: "base", holdout: true, wouldBe: "v_mfg", perDay: 6.8, rate: 0.044 },
  { version: "v_bank", holdout: false, wouldBe: null, perDay: 18, rate: 0.07 },
  { version: "base", holdout: true, wouldBe: "v_bank", perDay: 4.5, rate: 0.046 },
  { version: "base", holdout: false, wouldBe: null, perDay: 24, rate: 0.042 },
];
/** Generated rows for the sample page over the last `range` days (aggregated the way the query does). */
export function demoRows(range: Range, versionIds: string[]): { rows: AggRow[]; totalVisitors: number } {
  const rows: AggRow[] = [];
  for (const [k, arm] of DEMO_ARMS.entries()) {
    if (arm.version !== "base" && !versionIds.includes(arm.version)) continue;
    if (arm.wouldBe && !versionIds.includes(arm.wouldBe)) continue;
    let visitors = 0, fills = 0;
    for (let d = 0; d < range; d++) {
      const r = rng(k * 1000 + d + 7);
      const v = Math.round(arm.perDay * (0.75 + 0.5 * r()));
      visitors += v; for (let j = 0; j < v; j++) if (r() < arm.rate) fills++;
    }
    rows.push({ version_id: arm.version, holdout: arm.holdout, would_be: arm.wouldBe, visitors, views: Math.round(visitors * 1.3), fills });
  }
  const visitors = rows.reduce((s, r) => s + r.visitors, 0);
  return { rows, totalVisitors: visitors };
}
/** The sample's company-page visits (the approved companies), newest first. */
export function demoCompanies(range: Range, now = new Date()): CompanyAgg[] {
  const day = 86_400;
  const t0 = Math.floor(now.getTime() / 1000);
  const plan: [string, number[], number | null][] = [
    // account, days ago of each view, day ago of a form fill
    ["co_parker", [1, 1, 2, 4, 9, 9, 23], 2],
    ["co_fifth_third", [0, 3, 6, 40], null],
    ["co_cummins", [2, 5, 5, 61], 5],
    ["co_notion", [12, 33], null],
  ];
  const out: CompanyAgg[] = [];
  for (const [id, views, form] of plan) {
    const vs = views.filter((d) => d < range); const f = form != null && form < range ? form : null;
    if (!vs.length && f == null) continue;
    const ev: [number, string, string][] = [...vs.map((d, k) => [t0 - d * day - 3600 * (k + 2), "view", `company:${id}`] as [number, string, string]), ...(f != null ? [[t0 - f * day - 1800, "form", `company:${id}`] as [number, string, string]] : [])].sort((a, b) => b[0] - a[0]);
    out.push({ account_id: id, first_view: vs.length ? new Date((t0 - Math.max(...vs) * day - 3600 * (vs.length + 1)) * 1000).toISOString() : null, last_at: new Date(ev[0]![0] * 1000).toISOString(),
      views: vs.length, fills: f != null ? 1 : 0, version_id: `company:${id}`, events: ev });
  }
  return out.sort((a, b) => b.last_at.localeCompare(a.last_at));
}
/** Sample CRM deals (USD): the sample companies, plus every other demo target company (so "the rest" has pipeline too). */
export function demoDeals(accounts: { domain?: string }[]): DealAgg[] {
  const mine = new Set(DEMO_DEALS.map((d) => d.domain));
  const rest = accounts.map((a) => (a.domain ?? "").toLowerCase()).filter((d) => d && !mine.has(d) && !["notion.so", "acmecastings.com"].includes(d));
  return [...DEMO_DEALS, ...rest.filter((_, i) => i % 2 === 0).map((domain, i) => ({ domain, amount: 54_000 + ((i * 7919) % 9) * 7_500, currency: "USD" }))];
}
const DEMO_DEALS: DealAgg[] = [
  { domain: "parker.com", amount: 186_000, currency: "USD" }, { domain: "53.com", amount: 294_000, currency: "USD" },
  { domain: "cummins.com", amount: 72_000, currency: "USD" }, { domain: "capitalone.com", amount: 45_000, currency: "USD" },
];
