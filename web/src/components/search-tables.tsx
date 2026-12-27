"use client";
// Search's data tables: the Content audit "Top pages" table, shared by Content audit and Recommendations → Optimize.
import type { ReactNode } from "react";
import { fmt, Ring } from "@/components/shell";
import { Bar, Delta, Spark, useSort } from "@/components/datatable";
import { auditGain } from "@/lib/search-kit";
import type { SitePage } from "@/lib/types";

const hash = (k: string) => { let x = 0; for (const c of k) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };

/** 12 weeks of clicks ending at `now`, with the % change over the period. Deterministic per page. */
export function trendOf(key: string, now: number, change = ((hash(key) % 41) - 20)) {
  const start = now / (1 + change / 100);
  const trend = Array.from({ length: 12 }, (_, i) => Math.max(0, Math.round(start + ((now - start) * i) / 11 + ((hash(key + i) % 9) - 4) * Math.max(1, now / 60))));
  trend[11] = now;
  return { trend, change };
}

export type AuditRow = { url: string; title: string; keyword: string; score: number; topAvg: number; basis?: string; unscored?: boolean; position: number; posChange: number; clicks: number; trend: number[]; clickChange: number; impressions: number; ctr: number; gain: number };

/** `measured` (live): only what Search Console gave, so no trend line and no changes (trend = []). */
export function auditRows(pages: SitePage[], measured = false): AuditRow[] {
  return pages.map((p) => {
    if (measured) return { url: p.url, title: p.title, keyword: p.keyword, score: p.score, topAvg: p.topAvg, basis: p.basis, unscored: p.unscored, position: p.position ?? 999, posChange: 0, clicks: p.clicks, trend: [], clickChange: 0, impressions: p.impressions, ctr: p.impressions ? Math.round((p.clicks / p.impressions) * 1000) / 10 : 0, gain: auditGain(p) };
    const { trend, change } = trendOf(p.url + "t", p.clicks);
    return { url: p.url, title: p.title, keyword: p.keyword, score: p.score, topAvg: p.topAvg, position: p.position ?? 999, posChange: p.position ? (hash(p.url) % 7) - 3 : 0, clicks: p.clicks, trend, clickChange: change, impressions: p.impressions, ctr: p.impressions ? Math.round((p.clicks / p.impressions) * 1000) / 10 : 0, gain: auditGain(p) };
  });
}

/** "Top pages" for your own site: page, Content Score, position, traffic, impressions, CTR, could gain, one action. */
export function AuditTable({ rows, sc, action, onOpen, init = "gain" }: { rows: AuditRow[]; sc: boolean; action: (r: AuditRow) => ReactNode; onOpen?: (url: string) => void; init?: keyof AuditRow }) {
  const { sorted, Th } = useSort(rows, init);
  const maxGain = Math.max(1, ...rows.map((r) => r.gain));
  return (
    <div className="tcard"><table className="dt ah sx-audit">
      <thead><tr><th className="rank">#</th><Th k="title">Page</Th><Th k="score" num tip="Content Score, 0–100 against the top 10 for its keyword">Score</Th><Th k="position" num>Position</Th>
        {sc && <Th k="clicks" num tip="Clicks from Google, last 28 days; line = 12 weeks">Traffic</Th>}{sc && <Th k="impressions" num>Impr.</Th>}{sc && <Th k="ctr" num>CTR</Th>}
        <Th k="gain" num tip="Extra visits a month if it reaches the top pages' score, roughly">Could gain</Th><th /></tr></thead>
      <tbody>{sorted.map((r, i) => (
        <tr key={r.url} className={onOpen ? "click" : ""} onClick={onOpen ? () => onOpen(r.url) : undefined}>
          <td className="rank">{i + 1}</td>
          <td className="sx-page"><span className="lnk" title={r.title}>{r.title}</span><span className="sub">{r.url}{r.keyword ? ` · ${r.keyword}` : ""}</span></td>
          <td className="num">{r.unscored ? <span className="dim" title={r.basis}>–</span> : <span title={`${r.basis ? `${r.basis} · ` : ""}top pages average ${r.topAvg}`}><Ring score={r.score} size={30} /></span>}</td>
          <td className="num">{r.position === 999 ? <span className="dim">–</span> : <span className="sx-pos">{r.position}{r.trend.length > 0 && <Delta n={r.posChange} better="down" />}</span>}</td>
          {sc && <td className="num">{r.trend.length ? <span className="tcell"><Spark data={r.trend} /><span className="sx-tv">{fmt(r.clicks)}<br /><Delta n={r.clickChange} pct /></span></span> : fmt(r.clicks)}</td>}
          {sc && <td className="num">{fmt(r.impressions)}</td>}
          {sc && <td className="num">{r.impressions ? `${r.ctr.toFixed(1)}%` : "–"}</td>}
          <td className="num">{r.gain > 0 ? <Bar v={r.gain} max={maxGain} label={`+${fmt(r.gain)}`} /> : !r.unscored && r.topAvg - r.score >= 15 ? <span className="dim small" title="No search data for its keyword yet, so the visits can't be sized; it scores well below the pages that rank">{r.topAvg - r.score} points behind</span> : <span className="dim">–</span>}</td>
          <td className="num" onClick={(e) => e.stopPropagation()}>{action(r)}</td>
        </tr>))}</tbody>
    </table></div>
  );
}
