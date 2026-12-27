// Demo numbers for the Search tools that the store doesn't hold yet: a keyword's 12-month trend, CPC, traffic
// potential, SERP features, and clicks by position. Deterministic from the keyword, the same hash as lib/competitors.ts,
// so a keyword always shows the same numbers.
export const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };

/** Share of clicks by Google position. */
export const ctr = (pos: number) => (pos === 1 ? 0.28 : pos === 2 ? 0.16 : pos === 3 ? 0.1 : pos <= 5 ? 0.06 : pos <= 10 ? 0.025 : pos <= 20 ? 0.006 : 0.001);

/** Searches a month over the last 12 months, ending near today's volume. */
export function trend(keyword: string, volume: number) {
  const h = hash(keyword), slope = ((h % 21) - 8) / 100, peak = h % 12;
  return Array.from({ length: 12 }, (_, i) => Math.max(1, Math.round(volume * (1 - slope * (11 - i) / 11) * (1 + (i === peak ? 0.18 : 0) + ((hash(keyword + i) % 13) - 6) / 100))));
}

/** Cost per click in dollars; buying searches cost more. */
export const cpc = (keyword: string, commercial: boolean) => Math.round(((commercial ? 4 : 0.6) + (hash(keyword + "cpc") % (commercial ? 140 : 40)) / 10) * 100) / 100;

/** Visits the top page gets from all the searches it ranks for. */
export const potential = (keyword: string, volume: number) => Math.round(volume * (1.2 + (hash(keyword + "tp") % 220) / 100));

/** SERP features on the results page. */
export const features = (keyword: string, aiOverview?: boolean) => [aiOverview ? "AI Overview" : "", hash(keyword) % 3 === 0 ? "People also ask" : "", hash(keyword) % 4 === 1 ? "Featured snippet" : "", hash(keyword) % 5 === 2 ? "Video" : ""].filter(Boolean);

/** Weekly positions over the last 8 weeks, from 4 weeks ago, last week and now. */
export function positions(keyword: string, now: number, w1: number, w4: number) {
  const start = now + w4, prev = now + w1;
  return Array.from({ length: 8 }, (_, i) => i === 7 ? now : i === 6 ? prev : Math.max(1, Math.round(start + ((prev - start) * i) / 6 + ((hash(keyword + i) % 3) - 1))));
}

export const kdClass = (kd: number) => (kd < 30 ? "e" : kd < 50 ? "m" : kd < 70 ? "h" : "vh");
