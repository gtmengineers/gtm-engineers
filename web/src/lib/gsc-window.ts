// Search Console windows, one rule for every screen that shows its numbers: Performance, its Keywords tab, and
// Results. Google keeps Search Console days in Pacific time and about 16 months of them, and its newest 1–2 days are
// still filling. So:
//   · a window of N days ends on Pacific "yesterday", or on the last day we actually have (the warehouse lags ~3 days);
//   · "the period before" is the N days just before it, and a change is only shown when that period really has data
//     (else "—" with "No data before <day>");
//   · weeks are counted back from the window's end, and a week or day that isn't whole is marked "partial".
// Pure: no server or browser imports, so the check (pipeline/search/gsc-window.check.ts) runs it directly.

const DAY = 86_400_000;
export const PACIFIC = "America/Los_Angeles";
const at = (d: string) => Date.parse(`${d}T00:00:00Z`);
const iso = (t: number) => new Date(t).toISOString().slice(0, 10);
export const addDays = (d: string, n: number) => iso(at(d) + n * DAY);
export const daysBetween = (a: string, b: string) => Math.round((at(b) - at(a)) / DAY);

/** Today's date in Pacific time, as YYYY-MM-DD (Search Console's own calendar). */
export function pacificToday(now = new Date()): string {
  const p = new Intl.DateTimeFormat("en-CA", { timeZone: PACIFIC, year: "numeric", month: "2-digit", day: "2-digit" }).formatToParts(now);
  const v = (t: string) => p.find((x) => x.type === t)?.value ?? "";
  return `${v("year")}-${v("month")}-${v("day")}`;
}

export type GscWindow = {
  days: number; start: string; end: string; bStart: string; bEnd: string;
  /** The window's last day is one Google is still filling (its "fresh" data): the last point will read low. */
  partialEnd: boolean;
};

/** N days ending Pacific yesterday, or on `lastData` when that's earlier (the warehouse's last synced day). */
export function gscWindow(days: number, now = new Date(), lastData?: string | null): GscWindow {
  const today = pacificToday(now);
  let end = addDays(today, -1);
  if (lastData && lastData < end) end = lastData;
  const start = addDays(end, -(days - 1));
  const bEnd = addDays(start, -1), bStart = addDays(bEnd, -(days - 1));
  // Google finalises a day about 2 days later; anything newer is still moving.
  return { days, start, end, bStart, bEnd, partialEnd: end >= addDays(today, -2) };
}

/** Is "the period before" worth comparing with? Only when its data reaches back to (about) its first day: a period
 *  that's empty, or only has its last few days, would turn every number into a fake jump. `firstDay` = the earliest day
 *  with any data we know of, for the hover ("No data before Jul 3"). */
export function compareOk(w: Pick<GscWindow, "days" | "bStart" | "bEnd">, beforeDays: string[], nowDays: string[] = []): { ok: boolean; firstDay: string | null } {
  const inBefore = beforeDays.filter((d) => d >= w.bStart && d <= w.bEnd).sort();
  const all = [...inBefore, ...nowDays].sort();
  const firstDay = all[0] ?? null;
  if (!inBefore.length) return { ok: false, firstDay };
  const slack = Math.max(2, Math.floor(w.days * 0.1));
  return { ok: daysBetween(w.bStart, inBefore[0]!) <= slack, firstDay };
}

/** A change, or null when there's nothing fair to compare with. */
export const changeOf = (now: number, before: number, ok: boolean): number | null => (ok ? now - before : null);

export type DayPoint = { date: string; clicks: number; impressions: number; ctr: number; position: number };
export type WeekPoint = DayPoint & { days: number; partial: "week" | "day" | null };

/** Days → weeks counted back from `end`, so every week but possibly the oldest is whole. A week with fewer than 7 days
 *  of the window is "partial week"; when the window's last day is still filling, the newest week is marked too. */
export function weekBuckets(days: DayPoint[], w: Pick<GscWindow, "start" | "end" | "partialEnd">): WeekPoint[] {
  const span = daysBetween(w.start, w.end) + 1;
  const n = Math.ceil(span / 7);
  const out: WeekPoint[] = [];
  for (let i = 0; i < n; i++) {
    const last = addDays(w.end, -7 * (n - 1 - i));
    const first = addDays(last, -6) < w.start ? w.start : addDays(last, -6);
    const ds = days.filter((d) => d.date >= first && d.date <= last);
    const c = ds.reduce((s, d) => s + d.clicks, 0), im = ds.reduce((s, d) => s + d.impressions, 0);
    const len = daysBetween(first, last) + 1;
    out.push({ date: first, days: len, clicks: c, impressions: im, ctr: im ? Math.round((c / im) * 1000) / 10 : 0,
      position: im ? Math.round((ds.reduce((s, d) => s + d.position * d.impressions, 0) / im) * 10) / 10 : 0,
      partial: len < 7 ? "week" : i === n - 1 && w.partialEnd ? "week" : null });
  }
  return out;
}

/** Daily points, the last one marked "partial day" while Google is still filling it. */
export function dayPoints(days: DayPoint[], w: Pick<GscWindow, "end" | "partialEnd">): (DayPoint & { partial: "day" | null })[] {
  return days.map((d) => ({ ...d, partial: w.partialEnd && d.date === w.end ? "day" as const : null }));
}

/** Position bands for the Keywords tab, the way Search Console tools group them. */
export const BANDS = [["top3", "Top 3", 0, 3], ["p4", "4–10", 3, 10], ["p11", "11–20", 10, 20], ["p21", "21+", 20, Infinity]] as const;
export type Band = (typeof BANDS)[number][0];
export const bandOf = (pos: number): Band => (BANDS.find(([, , lo, hi]) => pos > lo && pos <= hi) ?? BANDS[3])[0];
