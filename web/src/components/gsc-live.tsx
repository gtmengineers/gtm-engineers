"use client";
// Search Console on Performance and its Keywords tab: one read, the same range chips, and
// a plain line saying where the numbers came from (synced, as Results reads them, or live while the sync catches up).
import { useEffect, useState } from "react";
import { fmtDay } from "@/lib/dates";

export type Totals = { clicks: number; impressions: number; ctr: number; position: number };
export type GLine = { key: string; clicks: number; impressions: number; ctr: number; position: number; dClicks: number | null; dPosition: number | null };
export type GReport = {
  range: string; start: string; end: string; totals: Totals; before: Totals; days: (Totals & { date: string })[]; queries: GLine[]; pages: GLine[]; firstDay: string | null;
  property: string; propertyNote: string | null;
  compare?: { ok: boolean; firstDay: string | null; bStart: string; bEnd: string }; partialEnd?: boolean;
  source?: "warehouse" | "live"; syncedTo?: string | null;
};
export const GSC_RANGES: [string, string][] = [["7d", "7 days"], ["28d", "28 days"], ["3m", "3 months"], ["16m", "16 months"]];
export const dShort = (iso: string) => fmtDay(`${iso}T00:00:00Z`, { utc: true });

export function useGscReport(site: string, range: string) {
  const [d, setD] = useState<GReport | null>(null); const [err, setErr] = useState<{ code?: string; error: string } | null>(null);
  useEffect(() => {
    if (!site) return; let on = true; setD(null); setErr(null);
    fetch(`/api/search/performance?domain=${encodeURIComponent(site)}&range=${range}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!on) return; if (r.ok && j.data) setD(j.data); else setErr({ code: j.code, error: j.error ?? "Search Console didn't answer. Try again in a few minutes." }); }).catch(() => on && setErr({ error: "You're offline." }));
    return () => { on = false; };
  }, [site, range]);
  return { d, err };
}

export function RangeChips({ range, set }: { range: string; set: (r: string) => void }) {
  return <div className="chips">{GSC_RANGES.map(([k, l]) => <button key={k} className={range === k ? "on" : ""} onClick={() => set(k)}>{l}</button>)}</div>;
}

/** "Synced to Nov 14" (warehouse, same as Results) or "Read live" (the sync hasn't caught up yet). */
export function sourceWords(d: Pick<GReport, "source" | "syncedTo">): { text: string; tip: string } | null {
  if (d.source === "warehouse") return { text: `Synced to ${dShort(d.syncedTo ?? "")}`, tip: "From your synced Search Console data, the same numbers Results shows. Google finalizes each day about 2–3 days later." };
  if (d.source === "live") return { text: "Read live", tip: "Read straight from Search Console, including Google's newest days, while your daily sync catches up. Results will match once it has." };
  return null;
}

/** A change only when the period before has data; otherwise "—" with why. */
export function noCompareTip(d: Pick<GReport, "compare">): string {
  const c = d.compare;
  return c?.firstDay ? `No data before ${dShort(c.firstDay)}, so there's nothing fair to compare with` : "No data in the period before, so there's nothing to compare with";
}
