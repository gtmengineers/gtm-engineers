// Performance: Search Console clicks, impressions, CTR and position by week, with markers on the weeks pages went
// live; keywords by position band; growing and declining pages; and the rank tracker.
import { demoSitePages } from "./demo-lazy";
import { isLive } from "./mode";
import type { State } from "./types";

const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };
export type Week = { label: string; clicks: number; impressions: number; ctr: number; position: number; marker?: string; partial?: "week" | "day" | null };
export type Tracked = { keyword: string; url: string; volume: number; pos: number | null; w1: number; w4: number; best: number | null; features: { name: string; you: boolean }[]; live: boolean };

export function performance(s: State) {
  const site = isLive() ? [] : demoSitePages();   // live: only real ranks (never Fernway's demo pages)
  const baseClicks = site.reduce((n, p) => n + p.clicks, 0) / 4;
  const baseImpr = site.reduce((n, p) => n + p.impressions, 0) / 4;
  const published = s.pages.filter((p) => p.state === "published");
  const extra = published.reduce((n, p) => n + (p.results?.weeks.at(-1)?.clicks ?? 0), 0);
  const extraImpr = published.reduce((n, p) => n + (p.results?.weeks.at(-1)?.impressions ?? 0), 0);
  const today = new Date(); today.setDate(today.getDate() + (s.dayOffset ?? 0));
  const weeks: Week[] = Array.from({ length: 16 }, (_, i) => {
    const d = new Date(today); d.setDate(d.getDate() - (15 - i) * 7);
    const label = d.toLocaleDateString("en-US", { day: "numeric", month: "short" });
    const wob = 0.92 + (hash(label) % 16) / 100;
    const share = i >= 16 - (published[0]?.results?.weeks.length ?? 0) ? (i - (16 - (published[0]?.results?.weeks.length ?? 0)) + 1) / Math.max(1, published[0]?.results?.weeks.length ?? 1) : 0;
    const clicks = Math.round(baseClicks * wob + extra * share);
    const impressions = Math.round(baseImpr * wob + extraImpr * share);
    return { label, clicks, impressions, ctr: impressions ? Math.round((clicks / impressions) * 1000) / 10 : 0, position: Math.round((19 - share * 2 + (hash(label + "p") % 20) / 10) * 10) / 10 };
  });
  const liveWeek = published.length ? 16 - (published[0]!.results?.weeks.length ?? 0) : -1;
  if (liveWeek >= 0 && liveWeek < 16) weeks[liveWeek]!.marker = `${published[0]!.keyword} went live`;
  // Rank tracker: every keyword you rank for or have a page in progress for.
  const seen = new Set<string>(); const tracked: Tracked[] = [];
  for (const p of s.pages.filter((x) => x.state !== "stopped" && x.state !== "proposed")) {
    if (seen.has(p.keyword)) continue; seen.add(p.keyword);
    const ws = p.results?.weeks ?? [];
    const now = ws.at(-1)?.position ?? p.position ?? null;
    const w1 = ws.length >= 2 && ws.at(-2)?.position && now ? (ws.at(-2)!.position! - now) : 0;
    const start = p.action === "improve" ? p.position : ws.find((w) => w.position)?.position;
    tracked.push({ keyword: p.keyword, url: p.publish?.liveUrl?.replace(/^https?:\/\/[^/]+/, "") ?? (p.url ?? "—"), volume: p.volume, pos: now, w1, w4: start && now ? start - now : 0, best: ws.reduce<number | null>((b, w) => (w.position && (!b || w.position < b) ? w.position : b), p.position ?? null), features: [{ name: "AI Overview", you: false }, { name: "People also ask", you: (p.results?.weeks.length ?? 0) > 2 }].filter((_, i) => i === 0 ? p.aiOverview : true), live: p.state === "published" });
  }
  for (const sp of site) if (!seen.has(sp.keyword) && sp.position) { seen.add(sp.keyword); tracked.push({ keyword: sp.keyword, url: sp.url, volume: sp.volume, pos: sp.position, w1: Math.max(-(sp.position - 1), (hash(sp.url) % 5) - 2), w4: Math.max(-(sp.position - 1), (hash(sp.url + "4") % 9) - 4), best: Math.max(1, sp.position - Math.max(0, (hash(sp.url + "4") % 9) - 4)), features: sp.position <= 3 ? [{ name: "Featured snippet", you: sp.position === 1 }] : [], live: true }); }
  const ranked = tracked.filter((t) => t.pos);
  const bands = [{ label: "Top 3", n: ranked.filter((t) => t.pos! <= 3).length }, { label: "4–10", n: ranked.filter((t) => t.pos! > 3 && t.pos! <= 10).length }, { label: "11–20", n: ranked.filter((t) => t.pos! > 10 && t.pos! <= 20).length }, { label: "21–100", n: ranked.filter((t) => t.pos! > 20).length }];
  const movers: { url: string; clicks: number; change: number; pos: number | null; posChange: number }[] = site.map((p) => ({ url: p.url, clicks: p.clicks, change: Math.round(p.clicks * ((f) => (f < 0 ? f * 1.9 : f))(((hash(p.url) % 41) - 20) / 100)), pos: p.position, posChange: p.position ? Math.max(-(p.position - 1), (hash(p.url + "4") % 9) - 4) * -1 : 0 }));
  published.forEach((p) => { const ws = p.results?.weeks ?? []; const now = ws.at(-1)?.position ?? null; const was = ws.find((w) => w.position)?.position ?? null; movers.push({ url: p.publish?.liveUrl?.replace(/^https?:\/\/[^/]+/, "") ?? p.keyword, clicks: ws.at(-1)?.clicks ?? 0, change: ws.at(-1)?.clicks ?? 0, pos: now, posChange: now && was ? now - was : 0 }); });
  const month = site.reduce((n, p) => n + p.clicks, 0) + published.reduce((n, p) => n + (p.results?.weeks.slice(-4).reduce((m, w) => m + w.clicks, 0) ?? 0), 0);
  return { month, weeks, tracked, bands, pages: movers, growing: [...movers].filter((m) => m.change > 0).sort((a, b) => b.change - a.change).slice(0, 5), declining: [...movers].filter((m) => m.change < 0).sort((a, b) => a.change - b.change).slice(0, 5) };
}

/** Live: one weekly rank check per keyword and week, newest week first (/api/search/tracking). */
export type RankRow = { week: string; keyword: string; pos: number | null; url: string | null; features: { name: string; you: boolean }[] };
/** Rank rows → tracked keywords: w1/w4 = places gained since 1 and 4 weeks ago; best = best position in the window;
 *  `line` = the real positions, oldest first (null = not in the top 100 that week). */
export function trackedFromRanks(rows: RankRow[], volume: (k: string) => number): (Tracked & { line: (number | null)[] })[] {
  const by = new Map<string, RankRow[]>();
  for (const r of rows) { const k = r.keyword.toLowerCase(); by.set(k, [...(by.get(k) ?? []), r]); }
  const weeks = [...new Set(rows.map((r) => r.week))].sort().reverse();
  const at = (rs: RankRow[], i: number) => rs.find((r) => r.week === weeks[i])?.pos ?? null;
  return [...by.values()].map((rs) => {
    const now = rs[0]!; const w1 = at(rs, 1), w4 = at(rs, 4) ?? rs.at(-1)?.pos ?? null;
    const best = rs.reduce<number | null>((b, r) => (r.pos && (!b || r.pos < b) ? r.pos : b), null);
    const line = weeks.slice(0, 8).reverse().map((w) => rs.find((r) => r.week === w)?.pos ?? null);
    return { keyword: now.keyword, url: now.url?.replace(/^https?:\/\/[^/]+/, "") || "—", volume: volume(now.keyword), pos: now.pos, w1: now.pos && w1 ? w1 - now.pos : 0, w4: now.pos && w4 && rs.length > 1 ? w4 - now.pos : 0, best, features: now.features ?? [], live: true, line };
  });
}
