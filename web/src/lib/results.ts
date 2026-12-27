// Results: the warehouse as one screen. One aggregation for live and demo: the server pulls slim rows through whRead
// (pipeline/wh/results.ts), the demo makes the same rows (lib/results-demo.ts), and buildResults turns them into tiles,
// deals by source and weekly series. Exact sums, no estimates.
import { fmtDay } from "./dates";
import { gscWindow } from "./gsc-window";

// 7d and 28d are Home's ranges (live fix 48); Results' own chips stay 30 days / 90 days / 12 months.
export type ResultsRange = "7d" | "28d" | "30d" | "90d" | "12m";
export const RANGES: [ResultsRange, string][] = [["30d", "30 days"], ["90d", "90 days"], ["12m", "12 months"]];
export const RANGE_DAYS: Record<ResultsRange, number> = { "7d": 7, "28d": 28, "30d": 30, "90d": 90, "12m": 365 };
export const isRange = (v: unknown): v is ResultsRange => typeof v === "string" && Object.hasOwn(RANGE_DAYS, v);

/** One number per day: a site total (channel null) or a Google Analytics channel's sessions. Ads are summed over campaigns. */
export type DayRow = { day: string; source: string; metric: string; channel: string | null; value: number };
/** A deal, as slim as the screen needs. `visited`: its account visited the site or clicked an ad before the deal opened. */
export type DealRow = { created: string | null; closed: string | null; won: boolean | null; amount: number | null; currency: string | null; heard: string | null; visited: boolean };
export type SourceRow = { source: string; status: string; lastSync: string | null; error: string | null; currency?: string | null };
/** `searchEnd`: the last day Search Console has in the warehouse. Its numbers use a window of the same length ending
 *  there (lib/gsc-window.ts), the same window Performance reads, so the two screens agree. */
export type ResultsInput = { days: DayRow[]; deals: DealRow[]; sources: SourceRow[]; adCurrency: string | null; hasVisits: boolean; demo?: boolean; searchEnd?: string | null };

export type SourceKey = "crm" | "analytics" | "search_console" | "bing" | "linkedin_ads" | "meta_ads" | "google_ads";
export type SourceState = { on: boolean; loading: boolean; failing: string | null; name: string; href: string; lastSync: string | null };
export type Pair = { now: number; before: number };
export type DealSource = { source: string; created: number; createdValue: number; won: number; wonValue: number; lost: number };
export type Week = { start: string; sessions: Record<string, number>; google: number; bing: number; linkedin: number; meta: number; gads: number; createdValue: number; wonValue: number };
export type ResultsData = {
  demo?: boolean;
  range: ResultsRange; start: string; end: string; prevStart: string; prevEnd: string;
  sources: Record<SourceKey, SourceState>;
  crm: null | { currency: string | null; otherCurrency: number; created: Pair; createdValue: Pair; won: Pair; wonValue: Pair; lost: Pair; bySource: DealSource[]; visited: null | { won: number; wonValue: number; created: number } };
  spend: null | { currency: string | null; total: Pair; linkedin: number; meta: number; gads: number; clicks: number };
  web: null | { sessions: Pair; keyEvents: Pair; channels: string[] };
  search: null | { clicks: Pair; impressions: Pair; google: number; bing: number; /** Search Console window, when it ends before the others. */ start?: string; end?: string };
  /** Spend and deal values share a currency, so "cost per won deal" and "pipeline per 1 spent" mean something. */
  comparable: boolean;
  weeks: Week[];
};

export const CRM_SOURCES: Record<string, string> = { zoho_crm: "Zoho CRM", hubspot: "HubSpot", salesforce: "Salesforce" };
const CRM_HREF: Record<string, string> = { zoho_crm: "zoho-crm", hubspot: "hubspot", salesforce: "salesforce" };
const SRC: Record<Exclude<SourceKey, "crm">, [string, string, string]> = {
  analytics: ["google_analytics", "Google Analytics", "analytics"],
  search_console: ["search_console", "Search Console", "search-console"],
  bing: ["bing_webmaster", "Bing", "bing-webmaster"],
  linkedin_ads: ["linkedin_ads", "LinkedIn Ads", "linkedin-ads"],
  meta_ads: ["meta_ads", "Meta Ads", "meta-ads"],
  google_ads: ["google_ads", "Google Ads", "google-ads"],
};
export const NOT_RECORDED = "Not recorded";
/** Spelling ties go to the capitalized one ("Google search" over "google search"). */
const lower = (v: string) => (v === v.toLowerCase() ? 1 : 0);
const DAY = 86_400_000;
const iso = (t: number) => new Date(t).toISOString().slice(0, 10);
const at = (d: string) => Date.parse(`${d}T00:00:00Z`);

/** The window: through yesterday (UTC), and the same number of days before it. */
export function windowOf(range: ResultsRange, today = new Date()) {
  const n = RANGE_DAYS[range];
  const e = Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate()) - DAY;
  const s = e - (n - 1) * DAY, pe = s - DAY, ps = pe - (n - 1) * DAY;
  const weeks = range === "12m" ? 52 : Math.ceil(n / 7);
  const cs = e - (weeks * 7 - 1) * DAY;
  return { start: iso(s), end: iso(e), prevStart: iso(ps), prevEnd: iso(pe), chartStart: iso(cs), weeks, from: iso(Math.min(ps, cs)) };
}

export function buildResults(input: ResultsInput, range: ResultsRange, today = new Date()): ResultsData {
  const w = windowOf(range, today);
  const inNow = (d: string | null) => !!d && d >= w.start && d <= w.end;
  const inPrev = (d: string | null) => !!d && d >= w.prevStart && d <= w.prevEnd;
  // Search Console's window ends on its last synced day (it stays ~3 days back), as on Performance.
  const sw = input.searchEnd && input.searchEnd < w.end ? gscWindow(RANGE_DAYS[range], today, input.searchEnd) : null;
  const inSearch = sw ? (d: string | null) => !!d && d >= sw.start && d <= sw.end : inNow;
  const inSearchPrev = sw ? (d: string | null) => !!d && d >= sw.bStart && d <= sw.bEnd : inPrev;
  const by = new Map(input.sources.map((s) => [s.source, s]));
  const state = (src: string | undefined, name: string, href: string): SourceState => {
    const r = src ? by.get(src) : undefined;
    return { on: !!r, loading: r?.status === "loading_history" || r?.status === "new", failing: r?.status === "failing" ? r.error || "Sync failing" : null, name, href: `/connections#${href}`, lastSync: r?.lastSync ?? null };
  };
  const crmSrc = Object.keys(CRM_SOURCES).find((k) => by.has(k));
  const sources = {
    crm: state(crmSrc, crmSrc ? CRM_SOURCES[crmSrc]! : "CRM", crmSrc ? CRM_HREF[crmSrc]! : "zoho-crm"),
    ...Object.fromEntries(Object.entries(SRC).map(([k, [src, name, href]]) => [k, state(src, name, href)])),
  } as Record<SourceKey, SourceState>;

  // Daily numbers: totals for now / before, and weekly buckets ending on the last day.
  const pair = (): Pair => ({ now: 0, before: 0 });
  const tot = new Map<string, Pair>();
  const weeks: Week[] = Array.from({ length: w.weeks }, (_, i) => ({ start: iso(at(w.chartStart) + i * 7 * DAY), sessions: {}, google: 0, bing: 0, linkedin: 0, meta: 0, gads: 0, createdValue: 0, wonValue: 0 }));
  const weekOf = (d: string) => { if (d < w.chartStart || d > w.end) return null; return weeks[Math.floor((at(d) - at(w.chartStart)) / (7 * DAY))] ?? null; };
  const chanTotal = new Map<string, number>();
  for (const r of input.days) {
    if (!by.has(r.source)) continue;   // a source that's off (Meta for now) stays out, whatever rows it left
    const v = Number(r.value) || 0;
    if (r.channel === null) {
      const k = `${r.source}:${r.metric}`; const p = tot.get(k) ?? pair();
      const [n, b] = r.source === "search_console" ? [inSearch, inSearchPrev] : [inNow, inPrev];
      if (n(r.day)) p.now += v; else if (b(r.day)) p.before += v;
      tot.set(k, p);
    }
    const wk = weekOf(r.day); if (!wk) continue;
    if (r.source === "google_analytics" && r.metric === "sessions" && r.channel !== null) { wk.sessions[r.channel] = (wk.sessions[r.channel] ?? 0) + v; if (inNow(r.day)) chanTotal.set(r.channel, (chanTotal.get(r.channel) ?? 0) + v); }
    else if (r.channel === null && r.metric === "clicks" && r.source === "search_console") wk.google += v;
    else if (r.channel === null && r.metric === "clicks" && r.source === "bing_webmaster") wk.bing += v;
    else if (r.channel === null && r.metric === "spend" && r.source === "linkedin_ads") wk.linkedin += v;
    else if (r.channel === null && r.metric === "spend" && r.source === "meta_ads") wk.meta += v;
    else if (r.channel === null && r.metric === "spend" && r.source === "google_ads") wk.gads += v;
  }
  const t = (src: string, m: string) => tot.get(`${src}:${m}`) ?? pair();
  const add = (a: Pair, b: Pair): Pair => ({ now: a.now + b.now, before: a.before + b.before });
  // Five biggest channels by name; the rest add up under "Other".
  const ranked = [...chanTotal.entries()].sort((a, b) => b[1] - a[1]).map(([c]) => c);
  const keep = new Set(ranked.slice(0, 5));
  if (ranked.length > 5) for (const wk of weeks) {
    const o: Record<string, number> = {}; let other = 0;
    for (const [c, v] of Object.entries(wk.sessions)) if (keep.has(c)) o[c] = v; else other += v;
    if (other) o.Other = other; wk.sessions = o;
  }
  const channels = [...ranked.slice(0, 5), ...(ranked.length > 5 ? ["Other"] : [])];

  // Deals: money in the main currency only (others counted, not added); counts include every deal.
  let crm: ResultsData["crm"] = null;
  if (sources.crm.on) {
    const curCount = new Map<string, number>();
    for (const d of input.deals) if (d.currency && (inNow(d.created) || inPrev(d.created) || inNow(d.closed) || inPrev(d.closed))) curCount.set(d.currency, (curCount.get(d.currency) ?? 0) + 1);
    const currency = [...curCount.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))[0]?.[0] ?? null;
    const money = (d: DealRow) => (!d.currency || !currency || d.currency === currency ? Number(d.amount) || 0 : 0);
    const c = { created: pair(), createdValue: pair(), won: pair(), wonValue: pair(), lost: pair() };
    const rows = new Map<string, DealSource & { key: string; names: Map<string, number> }>();
    let other = 0; const visited = { won: 0, wonValue: 0, created: 0 };
    for (const d of input.deals) {
      const createdNow = inNow(d.created), wonNow = d.won === true && inNow(d.closed), lostNow = d.won === false && inNow(d.closed);
      if (createdNow) { c.created.now++; c.createdValue.now += money(d); } else if (inPrev(d.created)) { c.created.before++; c.createdValue.before += money(d); }
      if (wonNow) { c.won.now++; c.wonValue.now += money(d); } else if (d.won === true && inPrev(d.closed)) { c.won.before++; c.wonValue.before += money(d); }
      if (lostNow) c.lost.now++; else if (d.won === false && inPrev(d.closed)) c.lost.before++;
      if (!createdNow && !wonNow && !lostNow) continue;
      if (d.currency && currency && d.currency !== currency) other++;
      if (d.visited) { if (createdNow) visited.created++; if (wonNow) { visited.won++; visited.wonValue += money(d); } }
      const name = (d.heard ?? "").trim() || NOT_RECORDED; const key = name.toLowerCase();
      const r = rows.get(key) ?? { key, source: name, created: 0, createdValue: 0, won: 0, wonValue: 0, lost: 0, names: new Map() };
      r.names.set(name, (r.names.get(name) ?? 0) + 1);
      if (createdNow) { r.created++; r.createdValue += money(d); }
      if (wonNow) { r.won++; r.wonValue += money(d); }
      if (lostNow) r.lost++;
      rows.set(key, r);
    }
    for (const d of input.deals) {
      if (d.created) { const wk = weekOf(d.created); if (wk) wk.createdValue += money(d); }
      if (d.won === true && d.closed) { const wk = weekOf(d.closed); if (wk) wk.wonValue += money(d); }
    }
    const bySource = [...rows.values()].map(({ key: _k, names, ...r }) => ({ ...r, source: [...names.entries()].sort((a, b) => b[1] - a[1] || lower(a[0]) - lower(b[0]) || a[0].localeCompare(b[0]))[0]![0] }))
      .sort((a, b) => (a.source === NOT_RECORDED ? 1 : 0) - (b.source === NOT_RECORDED ? 1 : 0) || b.wonValue - a.wonValue || b.createdValue - a.createdValue || a.source.localeCompare(b.source));
    crm = { currency, otherCurrency: other, ...c, bySource, visited: input.hasVisits ? visited : null };
  }

  const spendOn = sources.linkedin_ads.on || sources.meta_ads.on || sources.google_ads.on;
  const li = sources.linkedin_ads.on ? t("linkedin_ads", "spend") : pair(), me = sources.meta_ads.on ? t("meta_ads", "spend") : pair(), ga = sources.google_ads.on ? t("google_ads", "spend") : pair();
  const adCurrency = sources.linkedin_ads.on ? input.adCurrency : sources.google_ads.on ? by.get("google_ads")?.currency ?? null : by.get("meta_ads")?.currency ?? null;
  const clicksOf = (k: "linkedin_ads" | "meta_ads" | "google_ads") => (sources[k].on ? t(k, "clicks").now : 0);
  const spend: ResultsData["spend"] = spendOn ? { currency: adCurrency, total: add(add(li, me), ga), linkedin: li.now, meta: me.now, gads: ga.now, clicks: clicksOf("linkedin_ads") + clicksOf("meta_ads") + clicksOf("google_ads") } : null;
  const web: ResultsData["web"] = sources.analytics.on ? { sessions: t("google_analytics", "sessions"), keyEvents: t("google_analytics", "key_events"), channels } : null;
  const g = sources.search_console.on, b = sources.bing.on;
  const search: ResultsData["search"] = g || b ? {
    clicks: add(g ? t("search_console", "clicks") : pair(), b ? t("bing_webmaster", "clicks") : pair()),
    impressions: add(g ? t("search_console", "impressions") : pair(), b ? t("bing_webmaster", "impressions") : pair()),
    google: g ? t("search_console", "clicks").now : 0, bing: b ? t("bing_webmaster", "clicks").now : 0,
    ...(g && sw ? { start: sw.start, end: sw.end } : {}),
  } : null;
  const comparable = !!crm && !!spend && (crm.currency ?? "") === (spend.currency ?? "");
  const r2 = (v: number) => Math.round(v * 100) / 100;
  for (const wk of weeks) { wk.linkedin = r2(wk.linkedin); wk.meta = r2(wk.meta); wk.gads = r2(wk.gads); }
  if (spend) { spend.total = { now: r2(spend.total.now), before: r2(spend.total.before) }; spend.linkedin = r2(spend.linkedin); spend.meta = r2(spend.meta); spend.gads = r2(spend.gads); }
  return { demo: input.demo, range, start: w.start, end: w.end, prevStart: w.prevStart, prevEnd: w.prevEnd, sources, crm, spend, web, search, comparable, weeks };
}

// ---- words and numbers -------------------------------------------------------------------------------------------
const SYMBOL: Record<string, string> = { USD: "$", EUR: "€", GBP: "£", INR: "₹", AUD: "A$", CAD: "C$", SGD: "S$", JPY: "¥" };
const nf = (v: number, d = 0) => v.toLocaleString("en-US", { maximumFractionDigits: d, minimumFractionDigits: 0 });
/** Exact, with the currency's sign ("$782,500"); unknown currency → the bare number. */
export const money = (v: number, cur: string | null) => `${cur ? SYMBOL[cur] ?? `${cur} ` : ""}${nf(Math.round(v))}`;
/** Percent change, whole numbers; null when there's nothing to compare with. */
export const change = (p: Pair): number | null => (p.before ? Math.round(((p.now - p.before) / p.before) * 100) : null);
export const winRate = (won: number, lost: number) => (won + lost ? Math.round((won / (won + lost)) * 100) : null);
export const dayLabel = (d: string, year = false) => fmtDay(`${d}T00:00:00Z`, { year, utc: true });
