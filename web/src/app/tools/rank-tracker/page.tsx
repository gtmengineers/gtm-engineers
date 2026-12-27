"use client";
// Performance › Tracked: every keyword you track, with position and its weekly change, best, the last 8 weeks as a
// line, SV, traffic, the page and SERP features. Strip on top: visibility, avg position, top 3, top 10. Keywords added
// from Keywords show until their first check.
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { useEffect, useMemo, useState } from "react";
import { fmt, Shell } from "@/components/shell";
import { Delta, MetricStrip, Spark, useSort } from "@/components/datatable";
import { ctr, positions } from "@/components/tools-data";
import { Empty, PageHeader, Section, SkelStrip, SkelTable } from "@/components/ui";
import { PERFORMANCE_TABS, SubTabs } from "@/components/sub-tabs";
import { performance, trackedFromRanks, type RankRow, type Tracked } from "@/lib/performance";
import { useStore } from "@/lib/store";

type RRow = Tracked & { posN: number; prev: number | null; change: number; change4: number; traffic: number | null; line: number[] | null; /** null = no keyword data for it yet */ sv: number | null; waiting?: boolean };
type TrackedLine = Tracked & { line: (number | null)[]; waiting?: boolean };

/** Searches a month from the keyword data we already hold (plan, keyword map, "Track" from Keywords); null when
 * unknown, so traffic isn't shown as 0.
 */
function useVolume() {
  const s = useStore();
  return useMemo(() => {
    const m = new Map<string, number>();
    for (const t of s.trackedKeywords ?? []) if (t.volume) m.set(t.keyword.toLowerCase(), t.volume);
    for (const c of s.candidates) { if (c.volume) m.set(c.keyword.toLowerCase(), c.volume); }
    for (const p of s.pages) if (p.volume) m.set(p.keyword.toLowerCase(), p.volume);
    return (k: string) => m.get(k.toLowerCase()) ?? 0;
  }, [s.trackedKeywords, s.candidates, s.pages]);
}

/** Keywords added with "Track" that haven't had their first Monday check yet. */
function waiting(list: { keyword: string }[], extra: { keyword: string; volume?: number }[], volume: (k: string) => number): TrackedLine[] {
  const have = new Set(list.map((t) => t.keyword.toLowerCase()));
  return extra.filter((t) => !have.has(t.keyword.toLowerCase())).map((t) => ({ keyword: t.keyword, url: "—", volume: t.volume ?? volume(t.keyword), pos: null, w1: 0, w4: 0, best: null, features: [], live: true, line: [], waiting: true }));
}
const vis = (rs: { pos: number | null; volume: number | null }[]) => { const all = rs.reduce((n, r) => n + (r.volume ?? 0) * 0.28, 0); return all ? Math.round((rs.reduce((n, r) => n + (r.pos ? (r.volume ?? 0) * ctr(r.pos) : 0), 0) / all) * 1000) / 10 : 0; };

export default function RankTracker() {
  return isLive() ? <LiveRankTracker /> : <RankTrackerView />;
}

/** Live: the weekly rank checks from the server; nothing until the first Monday after pages are in the plan. */
function LiveRankTracker() {
  const s = useStore(); const volume = useVolume();
  const [rows, setRows] = useState<RankRow[] | null>(null);
  useEffect(() => { let on = true; fetch("/api/search/tracking", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { rows: [] })).then((j) => { if (on) setRows(j.rows ?? []); }).catch(() => on && setRows([])); return () => { on = false; }; }, []);
  const tracked = useMemo(() => { if (!rows) return []; const t = trackedFromRanks(rows, volume); return [...t, ...waiting(t, s.trackedKeywords ?? [], volume)]; }, [rows, volume, s.trackedKeywords]);
  if (rows === null) return <Shell><PageHeader title="Performance" /><SubTabs items={PERFORMANCE_TABS} /><div className="col sx-load"><SkelStrip /><SkelTable rows={6} cols={6} /></div></Shell>;
  return <RankTrackerView live={tracked} />;
}

function RankTrackerView({ live }: { live?: TrackedLine[] }) {
  const s = useStore(); const volume = useVolume();
  const d = useMemo(() => (live ? null : performance(s)), [s, live]);
  const demo = useMemo(() => (d ? [...d.tracked, ...waiting(d.tracked, s.trackedKeywords ?? [], volume)] : []), [d, s.trackedKeywords, volume]);
  const base = (t: Tracked & { waiting?: boolean }) => { const sv = t.volume || null; return { ...t, sv, posN: t.pos ?? 999, prev: t.pos ? t.pos + t.w1 : null, change: -t.w1, change4: -t.w4, traffic: t.pos && sv ? Math.round(sv * ctr(t.pos)) : null }; };
  const rows: RRow[] = live
    ? live.map((t) => ({ ...base(t), line: t.line.some((x) => x !== null) ? t.line.map((x) => x ?? 100) : null }))
    : demo.map((t) => ({ ...base(t), line: t.pos ? positions(t.keyword, t.pos, t.w1, t.w4) : null }));
  const ranked = rows.filter((t) => t.pos);
  const prevRows = rows.map((r) => ({ pos: r.prev, volume: r.volume }));
  const avg = (a: (number | null)[]) => { const v = a.filter((x): x is number => !!x); return v.length ? Math.round((v.reduce((n, x) => n + x, 0) / v.length) * 10) / 10 : 0; };
  const inTop = (n: number, a: (number | null)[]) => a.filter((p) => p && p <= n).length;
  const now = rows.map((r) => r.pos), before = rows.map((r) => r.prev);
  const visNow = vis(rows), visBefore = vis(prevRows);
  // Only show a change line when something changed.
  const wk = (n: number, better?: "down") => (n ? <><Delta n={n} better={better} />vs last week</> : <span className="dim">Same as last week</span>);
  return (
    <Shell>
      <PageHeader title="Performance" sub={<span title="Positions are checked on desktop Google every Monday">{`${rows.length} keywords · Google ${s.context?.country ?? "United States"} · `}<span className="chip" style={{ padding: "1px 8px", fontSize: 12 }}>Desktop</span></span>} /><SubTabs items={PERFORMANCE_TABS} />
      {!rows.length ? <Section><Empty icon="target" title="Nothing tracked yet" text="Keywords in your plan are checked every Monday. Add more from Keywords." action={<Link className="btn primary" href="/rankings/keywords">Open Keywords</Link>} /></Section> : <>
        <MetricStrip items={[
          { label: "Visibility", value: `${visNow}%`, sub: wk(Math.round((visNow - visBefore) * 10) / 10) },
          { label: "Avg position", value: avg(now) || "–", sub: wk(Math.round((avg(now) - avg(before)) * 10) / 10, "down") },
          { label: "Top 3", value: inTop(3, now), sub: wk(inTop(3, now) - inTop(3, before)) },
          { label: "Top 10", value: inTop(10, now), sub: <><Delta n={inTop(10, now) - inTop(10, before)} />{`of ${ranked.length} ranking`}</> },
        ]} />
        <Section title="Tracked keywords"><RankTable rows={rows} /></Section>
      </>}
    </Shell>
  );
}

function RankTable({ rows }: { rows: RRow[] }) {
  const { sorted, Th } = useSort(rows, "posN", 1);
  return (
    <div className="tcard"><div className="tscroll"><table className="dt ah">
      <thead><tr>
        <Th k="keyword">Keyword</Th>
        <Th k="posN" num tip="Position in Google now, and the change since last week">Position</Th>
        <Th k="change4" num tip="Change over the last 4 weeks (for a rewritten page, since before the rewrite)">4 weeks</Th>
        <Th k="best" num>Best</Th>
        <th className="num" title="Position, last 8 weeks (up = better)">Trend</th>
        <Th k="sv" num tip="Searches a month, from your keyword data">SV</Th>
        <Th k="traffic" num tip="Estimated visits a month from this keyword">Traffic</Th>
        <Th k="url">URL</Th>
        <th title="Green: you hold it. Gray: on the page, held by someone else.">SERP features</th>
      </tr></thead>
      <tbody>{sorted.map((t) => (
        <tr key={t.keyword}>
          <td><span className="lnk">{t.keyword}</span>{!t.live && <span className="small dim" style={{ marginLeft: 8 }} title="The page for it isn't live yet">· page in progress</span>}{t.waiting && <span className="small dim" style={{ marginLeft: 8 }} title="Added from Keywords · first check next Monday">· new</span>}</td>
          <td className="num">{t.pos ? <span className="poscell"><b>{t.pos}</b><Delta n={t.change} better="down" /></span> : <span className="dim">–</span>}</td>
          <td className="num"><Delta n={t.change4} better="down" /></td>
          <td className="num dim">{t.best ?? "–"}</td>
          <td className="num">{t.line ? <Spark data={t.line.map((p) => -p)} w={56} h={18} /> : <span className="dim">–</span>}</td>
          <td className="num">{t.sv ? fmt(t.sv) : <span className="dim" title="No keyword data for it yet">–</span>}</td>
          <td className="num">{t.traffic !== null ? fmt(t.traffic) : <span className="dim">–</span>}</td>
          <td className="urlcell">{t.url === "—" || t.url === "–" ? <span className="dim">–</span> : <span className="lnk small" title={t.url}>{t.url}</span>}</td>
          <td><span className="serpf">{t.features.length ? t.features.map((f) => <span key={f.name} className={f.you ? "you" : ""}>{f.name}</span>) : <i className="dim">–</i>}</span></td>
        </tr>))}</tbody>
    </table></div></div>
  );
}
