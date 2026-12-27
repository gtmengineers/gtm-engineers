// Home's number tiles, live (live fixes 47–48): the same warehouse numbers Results reads (/api/results), for Home's
// 7 / 28 / 90 days, turned into one value per tile. A tile with no warehouse source stays "–" and says so; a source
// still loading or failing says that instead of a made-up number.
import { winRate, type Pair, type ResultsData, type SourceKey, type Week } from "./results";

export type LiveNumber = { now: number; prev: number | null; series: number[]; currency?: string | null };
export type LiveTile =
  | { state: "ok"; n: LiveNumber }
  | { state: "loading" | "failing" | "off" | "none"; why: string; href?: string };

const r1 = (v: number) => Math.round(v * 10) / 10;
const ratio = (a: number, b: number, pct = false) => (b ? r1((a / b) * (pct ? 100 : 1)) : 0);
const pairN = (p: Pair, series: number[], currency?: string | null): LiveNumber => ({ now: p.now, prev: p.before, series, currency });

type Def = { src: SourceKey[]; get: (d: ResultsData, wk: (f: (w: Week) => number) => number[]) => LiveNumber | null };
const DEFS: Record<string, Def> = {
  pipeline: { src: ["crm"], get: (d, wk) => d.crm && pairN(d.crm.createdValue, wk((w) => w.createdValue), d.crm.currency) },
  won: { src: ["crm"], get: (d, wk) => d.crm && pairN(d.crm.wonValue, wk((w) => w.wonValue), d.crm.currency) },
  newdeals: { src: ["crm"], get: (d) => d.crm && pairN(d.crm.created, []) },
  winrate: { src: ["crm"], get: (d) => d.crm && { now: winRate(d.crm.won.now, d.crm.lost.now) ?? 0, prev: winRate(d.crm.won.before, d.crm.lost.before), series: [] } },
  dealsize: { src: ["crm"], get: (d) => d.crm && { now: Math.round(ratio(d.crm.wonValue.now, d.crm.won.now)), prev: d.crm.won.before ? Math.round(ratio(d.crm.wonValue.before, d.crm.won.before)) : null, series: [], currency: d.crm.currency } },
  conversions: { src: ["analytics"], get: (d) => d.web && pairN(d.web.keyEvents, []) },
  sessions: { src: ["analytics"], get: (d, wk) => d.web && pairN(d.web.sessions, wk((w) => Object.values(w.sessions).reduce((a, b) => a + b, 0))) },
  convrate: { src: ["analytics"], get: (d) => d.web && { now: ratio(d.web.keyEvents.now, d.web.sessions.now, true), prev: d.web.sessions.before ? ratio(d.web.keyEvents.before, d.web.sessions.before, true) : null, series: [] } },
  clicks: { src: ["search_console"], get: (d, wk) => d.search && pairN(d.search.clicks, wk((w) => w.google + w.bing)) },
  impressions: { src: ["search_console"], get: (d) => d.search && pairN(d.search.impressions, []) },
  ctr: { src: ["search_console"], get: (d) => d.search && { now: ratio(d.search.clicks.now, d.search.impressions.now, true), prev: d.search.impressions.before ? ratio(d.search.clicks.before, d.search.impressions.before, true) : null, series: [] } },
  spend: { src: ["google_ads", "linkedin_ads", "meta_ads"], get: (d, wk) => d.spend && pairN(d.spend.total, wk((w) => w.linkedin + w.meta + w.gads), d.spend.currency) },
  adclicks: { src: ["google_ads", "linkedin_ads", "meta_ads"], get: (d) => d.spend && { now: d.spend.clicks, prev: null, series: [] } },
};

/** One tile from the warehouse. `none` = Home has no warehouse numbers for it yet (stays "–"). */
export function liveTile(id: string, d: ResultsData | null): LiveTile {
  const def = DEFS[id];
  if (!def) return { state: "none", why: "Not read into Home yet" };
  if (!d) return { state: "loading", why: "Reading your numbers" };
  const srcs = def.src.map((k) => d.sources[k]);
  const on = srcs.filter((s) => s.on);
  if (!on.length) return { state: "off", why: "Not synced yet", href: srcs[0]?.href };
  const n = def.get(d, (f) => d.weeks.map(f));
  // Still loading its first history with nothing in yet: say so rather than show a 0.
  const empty = !!n && !n.now && !n.prev && on.every((s) => s.loading);
  if (n && !empty) return { state: "ok", n: { ...n, series: n.series.length >= 2 ? n.series : [] } };
  const bad = on.find((s) => s.failing);
  if (bad) return { state: "failing", why: "Sync failing", href: bad.href };
  return { state: "loading", why: "First numbers after the first sync", href: on[0]?.href };
}

/** Home's 7 / 28 / 90 days as the warehouse's range. */
export const homeRange = (days: 7 | 28 | 90) => (days === 7 ? "7d" : days === 28 ? "28d" : "90d") as "7d" | "28d" | "90d";
