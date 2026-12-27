"use client";
// Performance › Keywords: every search you show up for in Google, from your own Search Console, grouped by position
// (Top 3 · 4–10 · 11–20 · 21+), with clicks, impressions, CTR, position and the change vs the period before (only
// when that period has data). "Track" adds a keyword to the weekly rank checks (the Tracked tab). Demo shows Fernway's
// searches; live reads the same report as Performance.
import Link from "next/link";
import { useMemo, useState } from "react";
import { fmt, Shell } from "@/components/shell";
import { Delta, useSort } from "@/components/datatable";
import { Empty, PageHeader, Section, SkelStrip, SkelTable } from "@/components/ui";
import { PERFORMANCE_TABS, SubTabs } from "@/components/sub-tabs";
import { dShort, noCompareTip, RangeChips, sourceWords, useGscReport, type GLine } from "@/components/gsc-live";
import { Icon } from "@/components/icons";
import { BANDS, bandOf, type Band } from "@/lib/gsc-window";
import { demoQueries } from "@/lib/demo-lazy";
import { performance } from "@/lib/performance";
import { isLive } from "@/lib/mode";
import { act, useStore } from "@/lib/store";

export default function PerformanceKeywords() {
  return isLive() ? <LiveKeywords /> : <DemoKeywords />;
}

function DemoKeywords() {
  const [range, setRange] = useState("28d");
  const rows = useMemo(() => demoQueries(range), [range]);
  return <KeywordsView rows={rows} range={range} setRange={setRange} sub="Fernway demo data · Search Console" noCompare={range === "16m" ? "Google keeps 16 months, so there's no period before to compare with" : null} />;
}

function LiveKeywords() {
  const s = useStore(); const site = s.context?.site ?? "";
  const [range, setRange] = useState("28d");
  const { d, err } = useGscReport(site, range);
  const head = <><PageHeader title="Performance" sub="Reading Search Console" actions={<RangeChips range={range} set={setRange} />} /><SubTabs items={PERFORMANCE_TABS} /></>;
  if (!site || err?.code === "not_connected" || err?.code === "not_configured") return <Shell>{head}<Empty icon="search" title="Connect Search Console" text="Every search you show up for, with clicks and position, from your own Search Console." action={<Link className="btn primary" href="/connections#search-console">Connect Search Console</Link>} /></Shell>;
  if (err) return <Shell>{head}<Empty icon="search" title="Couldn't load Search Console" text={err.error} action={<Link className="btn" href="/connections#search-console">Check the connection</Link>} /></Shell>;
  if (!d) return <Shell>{head}<div className="col sx-load"><SkelStrip /><SkelTable rows={8} cols={6} /></div></Shell>;
  const src = sourceWords(d);
  return <KeywordsView rows={d.queries} range={range} setRange={setRange}
    sub={<span title={src?.tip}>{dShort(d.start)} – {dShort(d.end)}{src ? ` · ${src.text}` : ""}</span>}
    noCompare={d.compare && !d.compare.ok ? noCompareTip(d) : null} />;
}

type KRow = GLine & { band: Band; tracked: boolean };

function KeywordsView({ rows, range, setRange, sub, noCompare }: { rows: GLine[]; range: string; setRange: (r: string) => void; sub: React.ReactNode; noCompare: string | null }) {
  const s = useStore();
  const [band, setBand] = useState<Band | "all">("all"); const [find, setFind] = useState("");
  // Already checked each Monday: the plan's keywords, ones added here, and (demo) the site's ranked pages the tracker shows.
  const demoTracked = useMemo(() => (isLive() ? [] : performance(s).tracked.map((t) => t.keyword.toLowerCase())), [s]);
  const tracked = new Set([...(s.trackedKeywords ?? []).map((t) => t.keyword.toLowerCase()), ...s.pages.filter((p) => p.state !== "stopped" && p.state !== "proposed").map((p) => p.keyword.toLowerCase()), ...demoTracked]);
  const all: KRow[] = rows.map((r) => ({ ...r, band: bandOf(r.position), tracked: tracked.has(r.key.toLowerCase()) }));
  const count = (b: Band) => all.filter((r) => r.band === b).length;
  const shown = all.filter((r) => (band === "all" || r.band === band) && (!find.trim() || r.key.toLowerCase().includes(find.trim().toLowerCase())));
  // Volume for Track: from the keyword data we already hold (plan, candidates), when known.
  const volumeOf = (k: string) => [...s.pages, ...s.candidates].find((p) => p.keyword.toLowerCase() === k.toLowerCase())?.volume;
  return (
    <Shell>
      <PageHeader title="Performance" sub={sub} actions={<RangeChips range={range} set={setRange} />} />
      <SubTabs items={PERFORMANCE_TABS} />
      <Section>
        <div className="ptiles">
          {BANDS.map(([b, label]) => (
            <button key={b} className={`stat ptile${band === b ? " on" : ""}`} aria-pressed={band === b} onClick={() => setBand(band === b ? "all" : b)} title={band === b ? "Show every keyword" : `Show keywords at position ${label}`}>
              <span className="stl">{label}</span><span className="stv">{fmt(count(b))}</span>
              <span className="stn dim">{fmt(all.filter((r) => r.band === b).reduce((n, r) => n + r.clicks, 0))} clicks</span>
            </button>
          ))}
        </div>
      </Section>
      <Section title={<div className="chips"><button className={band === "all" ? "on" : ""} onClick={() => setBand("all")}>All {all.length}</button>{BANDS.map(([b, label]) => <button key={b} className={band === b ? "on" : ""} onClick={() => setBand(b)}>{label} {count(b)}</button>)}</div>}
        action={<input className="input" aria-label="Filter keywords" placeholder="Filter keywords" style={{ width: 200 }} value={find} onChange={(e) => setFind(e.target.value)} />}>
        {shown.length ? <KTable rows={shown} noCompare={noCompare} track={(r) => act.trackKeyword(r.key, volumeOf(r.key))} />
          : <Empty icon="search" title={find || band !== "all" ? "Nothing matches" : "No searches in this range"} text={find || band !== "all" ? undefined : "Google leaves out rare searches for privacy"} />}
      </Section>
    </Shell>
  );
}

function KTable({ rows, noCompare, track }: { rows: KRow[]; noCompare: string | null; track: (r: KRow) => void }) {
  const { sorted, Th } = useSort(rows, "clicks");
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="key">Keyword</Th><Th k="clicks" num>Clicks</Th><Th k="impressions" num>Impressions</Th><Th k="ctr" num>CTR</Th><Th k="position" num tip="Average position in Google for this range">Position</Th><Th k="dClicks" num tip="Change in clicks vs the period before">Change</Th><th /></tr></thead>
      <tbody>{sorted.slice(0, 500).map((r, i) => <tr key={r.key}>
        <td className="rank">{i + 1}</td>
        <td>{r.key}</td>
        <td className="num">{fmt(r.clicks)}</td>
        <td className="num">{fmt(r.impressions)}</td>
        <td className="num">{r.ctr}%</td>
        <td className="num"><span className="sx-pos">{r.position.toFixed(1)}{!noCompare && r.dPosition !== null && <Delta n={Math.round(r.dPosition * 10) / 10} better="down" />}</span></td>
        <td className="num">{noCompare || r.dClicks === null ? <span className="dim" title={noCompare ?? "Not seen in the period before"}>—</span> : <Delta n={r.dClicks} />}</td>
        <td className="num">{r.tracked ? <Link className="small dim" href="/tools/rank-tracker" title="Checked every Monday · open Tracked">Tracked</Link>
          : <button className="btn ghost small" title="Check its position every Monday (Tracked tab)" onClick={() => track(r)}><Icon name="plus" size={12} />Track</button>}</td>
      </tr>)}</tbody>
    </table>{sorted.length > 500 && <div className="tiny dim" style={{ padding: 8 }}>Showing 500 of {fmt(sorted.length)} · filter to find the rest</div>}</div>
  );
}
