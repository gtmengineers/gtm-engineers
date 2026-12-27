// Results demo: the warehouse rows a company like Fernway would have, the same every time for a given day, then run
// through the same buildResults as live. Website by channel, Search Console + Bing, LinkedIn Ads, and CRM deals with
// "how did you hear".
import { buildResults, windowOf, type DayRow, type DealRow, type ResultsData, type ResultsRange } from "./results";

const DAY = 86_400_000;
const iso = (t: number) => new Date(t).toISOString().slice(0, 10);
function rng(seed: string) {
  let h = 2166136261; for (let i = 0; i < seed.length; i++) { h ^= seed.charCodeAt(i); h = Math.imul(h, 16777619); }
  return () => { h += 0x6d2b79f5; let t = h; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
const EPOCH = Date.UTC(2024, 5, 1);
// Weekday sessions and yearly growth per channel.
const CHANNELS: [string, number, number][] = [["Organic Search", 300, 0.5], ["Direct", 135, 0.15], ["Referral", 44, 0.2], ["Organic Social", 36, 0.35], ["Email", 21, 0.1], ["Unassigned", 8, 0]];
// "How did you hear about us" as people type it in the CRM: share of deals, win chance, typical size.
const HEARD: [string | null, number, number, number][] = [
  ["Google search", 26, 0.3, 14000], ["LinkedIn ad", 17, 0.2, 19000], ["Partner referral", 11, 0.46, 24000], ["G2", 10, 0.34, 12000],
  ["Outbound email", 11, 0.16, 21000], ["Word of mouth", 9, 0.41, 16000], ["Podcast", 4, 0.27, 15000], [null, 12, 0.22, 13000],
];
const HEARD_TOTAL = HEARD.reduce((n, h) => n + h[1], 0);

export function demoResults(range: ResultsRange, today = new Date()): ResultsData {
  const w = windowOf(range, today);
  const from = Date.parse(`${w.from}T00:00:00Z`), end = Date.parse(`${w.end}T00:00:00Z`);
  const days: DayRow[] = []; const deals: DealRow[] = [];
  for (let t = from - 120 * DAY; t <= end; t += DAY) {
    const d = iso(t), r = rng(`fernway:${d}`), yrs = (t - EPOCH) / (365 * DAY);
    const dow = new Date(t).getUTCDay(), weekend = dow === 0 || dow === 6, wk = weekend ? 0.42 : 1;
    const noise = () => 0.88 + r() * 0.24;
    // Deals start before the window too, so some close inside it.
    const lambda = (weekend ? 0.06 : 0.6) * (1 + 0.25 * yrs);
    let n = 0; for (let p = Math.exp(-lambda), s = r(); s > p; s *= r()) n++;
    for (let i = 0; i < n; i++) {
      let pick = r() * HEARD_TOTAL, h = HEARD[0]!; for (const x of HEARD) { if ((pick -= x[1]) <= 0) { h = x; break; } }
      const amount = Math.round((h[3] * (0.45 + r() * 1.4)) / 500) * 500;
      const out = r(), close = t + Math.round(18 + r() * 75) * DAY;
      const won = out < h[2] ? true : out < h[2] + 0.5 ? false : null;
      const closed = won !== null && close <= end ? iso(close) : null;
      deals.push({ created: d, closed, won: closed ? won : null, amount, currency: "USD", heard: h[0], visited: r() < (won ? 0.68 : 0.42) });
    }
    if (t < from) continue;
    let organic = 0, total = 0;
    for (const [ch, base, grow] of CHANNELS) {
      const v = Math.round(base * wk * (1 + grow * yrs) * noise());
      if (ch === "Organic Search") organic = v;
      total += v; days.push({ day: d, source: "google_analytics", metric: "sessions", channel: ch, value: v });
    }
    // LinkedIn Ads: weekday budget, raised four months ago; paid social visits follow the spend.
    const spend = Math.round((weekend ? 95 : 300) * (t > end - 120 * DAY ? 1.3 : 1) * noise() * 100) / 100;
    const paid = Math.round(spend * 0.27 * noise());
    days.push({ day: d, source: "google_analytics", metric: "sessions", channel: "Paid Social", value: paid });
    total += paid;
    days.push({ day: d, source: "google_analytics", metric: "sessions", channel: null, value: total });
    days.push({ day: d, source: "google_analytics", metric: "key_events", channel: null, value: Math.round(total * 0.016 * noise()) });
    days.push({ day: d, source: "linkedin_ads", metric: "spend", channel: null, value: spend }, { day: d, source: "linkedin_ads", metric: "clicks", channel: null, value: Math.round(spend / 9.4) });
    const gc = Math.round(organic * 1.1 * noise()), bc = Math.round(gc * 0.065 * noise());
    days.push({ day: d, source: "search_console", metric: "clicks", channel: null, value: gc }, { day: d, source: "search_console", metric: "impressions", channel: null, value: Math.round(gc * 36 * noise()) });
    days.push({ day: d, source: "bing_webmaster", metric: "clicks", channel: null, value: bc }, { day: d, source: "bing_webmaster", metric: "impressions", channel: null, value: Math.round(bc * 28 * noise()) });
  }
  const ago = (h: number) => new Date(today.getTime() - h * 3600_000).toISOString();
  const sources = [
    { source: "hubspot", status: "ok", lastSync: ago(0.6), error: null }, { source: "google_analytics", status: "ok", lastSync: ago(7), error: null },
    { source: "search_console", status: "ok", lastSync: ago(5), error: null }, { source: "bing_webmaster", status: "ok", lastSync: ago(9), error: null },
    { source: "linkedin_ads", status: "ok", lastSync: ago(3), error: null },
  ];
  return buildResults({ days, deals, sources, adCurrency: "USD", hasVisits: true, demo: true }, range, today);
}
