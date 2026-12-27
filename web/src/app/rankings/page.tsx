"use client";
// Performance: Search Console clicks, impressions, CTR and position by week with markers when your pages went live,
// a traffic goal, keywords by position band, growing and declining pages, then the rank tracker (position, 1-week and
// 4-week change, best, SERP features).
import Link from "next/link";
import { LiveEmpty } from "@/components/live-empty";
import { isLive } from "@/lib/mode";
import { useMemo, useState } from "react";
import { fmt, recCount, Shell, Tip } from "@/components/shell";
import { auditGain } from "@/lib/search-kit";
import { performance, type Week } from "@/lib/performance";
import { act, useStore } from "@/lib/store";
import { Empty, Glyph, List, PageHeader, Row, Section, SkelStrip, SkelTable } from "@/components/ui";
import { PERFORMANCE_TABS, SubTabs } from "@/components/sub-tabs";
import { Delta, Spark, useSort } from "@/components/datatable";
import { trendOf } from "@/components/search-tables";
import { BingSection } from "@/components/bing-performance";
import { dShort, noCompareTip, RangeChips, sourceWords, useGscReport, type GLine } from "@/components/gsc-live";
import { dayPoints, weekBuckets } from "@/lib/gsc-window";

type Metric = "clicks" | "impressions" | "ctr" | "position";

function Chart({ weeks, metric }: { weeks: Week[]; metric: Metric }) {
  const W = 1100, H = 240, L = 48, R = 28, T = 24, B = 26;
  const vals = weeks.map((w) => w[metric]);
  let max = Math.max(...vals, 1); let min = 0;
  if (metric === "position") {
    // At least 10 positions on the axis, so a move of 0.3 doesn't look like a cliff.
    const lo = Math.min(...vals), hi = Math.max(...vals), mid = (lo + hi) / 2, span = Math.max(10, Math.ceil(hi - lo) + 2);
    min = Math.max(1, Math.floor(mid - span / 2)); max = min + span;
  }
  const y = (v: number) => (metric === "position" ? T + ((v - min) / Math.max(1, max - min)) * (H - T - B) : H - B - ((v - min) / Math.max(1, max - min)) * (H - T - B));
  const x = (i: number) => L + (i * (W - L - R)) / Math.max(1, weeks.length - 1);
  const pts = weeks.map((w, i) => `${x(i)},${y(w[metric])}`).join(" ");
  // Whole-number ticks for counts, so small numbers don't read "1, 1, 0".
  const ticks = [...new Set([0, 0.5, 1].map((f) => (metric === "position" ? min + f * (max - min) : metric === "ctr" ? f * max : Math.round(f * max))))];
  const label = (v: number) => (metric === "ctr" ? `${v.toFixed(1)}%` : metric === "position" ? `#${Math.round(v)}` : fmt(Math.round(v)));
  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: "100%", height: "auto", display: "block" }}>
      <defs><linearGradient id="perf-fill" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stopColor="var(--acc)" stopOpacity=".14" /><stop offset="1" stopColor="var(--acc)" stopOpacity="0" /></linearGradient></defs>
      {ticks.map((t) => <g key={t}><line x1={L} x2={W - R} y1={y(t)} y2={y(t)} stroke="var(--n150)" /><text x={L - 8} y={y(t) + 4} fontSize={11} textAnchor="end" fill="var(--n400)">{label(t)}</text></g>)}
      {weeks.map((w, i) => w.marker ? <g key={i}><line x1={x(i)} x2={x(i)} y1={T - 8} y2={H - B} stroke="var(--n300)" strokeDasharray="3 3" /><text x={x(i) > W * 0.7 ? x(i) - 4 : x(i) + 4} textAnchor={x(i) > W * 0.7 ? "end" : "start"} y={T - 10} fontSize={11} fill="var(--ink2)">{w.marker}</text></g> : null)}
      {metric !== "position" && <polygon points={`${x(0)},${H - B} ${pts} ${x(weeks.length - 1)},${H - B}`} fill="url(#perf-fill)" />}
      <polyline points={pts} fill="none" stroke="var(--acc)" strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
      {/* A week or day that isn't whole is drawn hollow, and the newest one says so. */}
      {weeks.map((w, i) => w.partial ? <circle key={`p${i}`} cx={x(i)} cy={y(vals[i]!)} r={3.5} fill="var(--bg, #fff)" stroke="var(--acc)" strokeWidth={1.5}><title>{`Partial ${w.partial}: not every day is in yet`}</title></circle> : null)}
      {!weeks.at(-1)!.partial && <circle cx={x(weeks.length - 1)} cy={y(vals.at(-1)!)} r={3.5} fill="var(--acc)" />}
      {weeks.at(-1)!.partial && <text x={x(weeks.length - 1) - 6} y={y(vals.at(-1)!) + 18 > H - B - 4 ? y(vals.at(-1)!) - 10 : y(vals.at(-1)!) + 18} fontSize={11} textAnchor="end" fill="var(--n400)">partial {weeks.at(-1)!.partial}</text>}
      {/* About 10 dates along the bottom, whatever the range (90 daily points would overlap). */}
      {(() => { const step = Math.max(2, Math.ceil(weeks.length / 10)); return weeks.map((w, i) => (weeks.length - 1 - i) % step === 0 ? <text key={`${w.label}-${i}`} x={x(i)} y={H - 6} fontSize={11} textAnchor="middle" fill="var(--n400)">{w.label}</text> : null); })()}
    </svg>
  );
}

type Perf = ReturnType<typeof performance>;

export default function Performance() {
  return isLive() ? <LivePerformance /> : <PerformanceView />;
}

/** Live: Search Console the way Google shows it. A range like Google's chips, totals against the period before, the
 * daily chart, every query and every page, and a plain warning when the connected property isn't where the site
 * lives. Not connected → the connect step. Synced numbers first, a change only when the period before has data,
 * partial weeks and days marked on the chart. */
function LivePerformance() {
  const s = useStore(); const site = s.context?.site ?? "";
  const [range, setRange] = useState("3m");
  const { d, err } = useGscReport(site, range);
  const [picked, setMetric] = useState<Metric>("clicks"); const [tab, setTab] = useState<"queries" | "pages">("queries"); const [find, setFind] = useState("");
  const chips = <RangeChips range={range} set={setRange} />;
  const connect = <LiveEmpty title="Performance" icon="bars" heading="Connect Search Console" text="Clicks, impressions, positions, every search term and page, from your own Search Console." href="/connections#search-console" cta="Connect Search Console" />;
  if (!site) return <Shell>{connect}</Shell>;
  // No Search Console but Bing connected → Bing's numbers, with one line to add Google's. Neither → connect.
  if (err?.code === "not_connected" || err?.code === "not_configured") return <Shell><BingSection site={site} range={range} off={connect} head={<>
    <PageHeader title="Performance" sub="Bing Webmaster Tools" actions={chips} /><SubTabs items={PERFORMANCE_TABS} />
    <div className="connline small" style={{ marginBottom: 16 }}><span className="dim">Connect Search Console for Google&apos;s numbers</span><Link className="btn small" href="/connections#search-console">Connect Search Console</Link></div>
  </>} /></Shell>;
  if (err) return <Shell><LiveEmpty title="Performance" icon="bars" heading="Couldn't load Search Console" text={err.error} href="/connections#search-console" cta="Check the connection" /></Shell>;
  if (!d) return <Shell><PageHeader title="Performance" sub="Reading Search Console" actions={chips} /><SubTabs items={PERFORMANCE_TABS} /><div className="col sx-load"><SkelStrip /><SkelTable rows={6} cols={5} /></div></Shell>;
  // 16 months: one point a week, counted back from the last day so only the oldest week can be short; otherwise one a
  // day, as Google draws it. A week or day that isn't whole is marked "partial" on the chart.
  const win = { start: d.start, end: d.end, partialEnd: !!d.partialEnd };
  const points: Week[] = range === "16m"
    ? weekBuckets(d.days, win).filter((w, i, a) => a.slice(0, i + 1).some((x) => x.impressions > 0)).map((w) => ({ label: dShort(w.date), clicks: w.clicks, impressions: w.impressions, ctr: w.ctr, position: w.position, partial: w.partial }))
    : dayPoints(d.days.map((x) => ({ ...x })), win).map((x) => ({ label: dShort(x.date), clicks: x.clicks, impressions: x.impressions, ctr: x.ctr, position: x.position, partial: x.partial }));
  const t = d.totals, b = d.before;
  const cmp = d.compare?.ok ?? true;
  const tile = (k: Metric, label: string, v: string, delta: number, unit = "") => (
    <button className={`stat ptile${picked === k ? " on" : ""}`} onClick={() => setMetric(k)} title={cmp ? `vs ${dShort(d.compare?.bStart ?? d.start)} – ${dShort(d.compare?.bEnd ?? d.start)}` : noCompareTip(d)}>
      <span className="stl">{label}</span><span className="stv">{v}</span>
      {cmp ? <span className={`stn ${(k === "position" ? delta < 0 : delta > 0) ? "good" : ""}`}>{delta > 0 ? "+" : ""}{k === "position" || k === "ctr" ? delta.toFixed(1) : fmt(Math.round(delta))}{unit}</span>
        : <span className="stn dim">—</span>}
    </button>
  );
  const rows = (tab === "queries" ? d.queries : d.pages).map((r) => ({ ...r, key: tab === "pages" ? r.key.replace(/^https?:\/\/[^/]+/, "") || "/" : r.key }))
    .filter((r) => !find.trim() || r.key.toLowerCase().includes(find.trim().toLowerCase()));
  const src = sourceWords(d);
  return (
    <Shell>
      <PageHeader title="Performance" sub={<span title={`Search Console property: ${d.property}${src ? ` · ${src.tip}` : ""}`}>{dShort(d.start)} – {dShort(d.end)}{d.firstDay && d.firstDay > d.start ? ` · data from ${dShort(d.firstDay)}` : ""}{src ? ` · ${src.text}` : ""}</span>} actions={chips} />
      <SubTabs items={PERFORMANCE_TABS} />
      {d.propertyNote && <div className="card" role="alert" style={{ borderColor: "var(--wa, #d99a00)", marginBottom: 16 }}><div className="small"><b>Most of your data is missing.</b> {d.propertyNote}</div><Link className="btn small" style={{ marginTop: 8 }} href="/connections#search-console">Open Connections</Link></div>}
      <Section>
        <div className="ptiles">
          {tile("clicks", "Clicks", fmt(t.clicks), t.clicks - b.clicks)}
          {tile("impressions", "Impressions", fmt(t.impressions), t.impressions - b.impressions)}
          {tile("ctr", "CTR", `${t.ctr}%`, t.ctr - b.ctr, " pts")}
          {tile("position", "Avg position", t.position.toFixed(1), t.position - b.position)}
        </div>
        <div className="card"><div className="spread"><h2 className="cardh">{({ clicks: "Clicks", impressions: "Impressions", ctr: "CTR", position: "Average position" } as const)[picked]}</h2><span className="tiny dim">{range === "16m" ? "By week" : "By day"}{picked === "position" ? " · higher on the chart is better" : ""}</span></div>{points.length ? <Chart weeks={points} metric={picked} /> : <div className="small dim">No data in this range</div>}</div>
      </Section>
      <Section title={<div className="chips"><button className={tab === "queries" ? "on" : ""} onClick={() => setTab("queries")}>Queries {d.queries.length}</button><button className={tab === "pages" ? "on" : ""} onClick={() => setTab("pages")}>Pages {d.pages.length}</button></div>}
        action={<input className="input" aria-label="Filter" placeholder={tab === "queries" ? "Filter queries" : "Filter pages"} style={{ width: 200 }} value={find} onChange={(e) => setFind(e.target.value)} />}>
        {rows.length ? <GTable rows={rows} kind={tab} noCompare={cmp ? null : noCompareTip(d)} /> : <Empty icon="search" title={find ? "Nothing matches" : "Nothing in this range"} text={tab === "queries" ? "Google leaves out rare searches for privacy" : undefined} />}
        {tab === "queries" && d.queries.length > 0 && <p className="tiny dim" style={{ marginTop: 8 }} title="Google hides searches made by very few people. The totals above include them; this list can't.">Rare searches are hidden by Google, so these add up to less than the totals</p>}
      </Section>
      {/* Bing's numbers too, from their own Bing Webmaster Tools key */}
      <BingSection site={site} range={range} />
    </Shell>
  );
}

function GTable({ rows, kind, noCompare }: { rows: GLine[]; kind: "queries" | "pages"; noCompare: string | null }) {
  const { sorted, Th } = useSort(rows, "clicks");
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="key">{kind === "queries" ? "Query" : "Page"}</Th><Th k="clicks" num>Clicks</Th><Th k="impressions" num>Impressions</Th><Th k="ctr" num>CTR</Th><Th k="position" num>Position</Th><Th k="dClicks" num tip="Change in clicks vs the period before">Change</Th></tr></thead>
      <tbody>{sorted.slice(0, 500).map((r, i) => <tr key={r.key}>
        <td className="rank">{i + 1}</td>
        <td><span className={kind === "pages" ? "lnk" : ""}>{r.key}</span></td>
        <td className="num">{fmt(r.clicks)}</td>
        <td className="num">{fmt(r.impressions)}</td>
        <td className="num">{r.ctr}%</td>
        <td className="num"><span className="sx-pos">{r.position.toFixed(1)}{r.dPosition !== null && <Delta n={Math.round(r.dPosition * 10) / 10} better="down" />}</span></td>
        <td className="num">{r.dClicks === null || noCompare ? <span className="dim" title={noCompare ?? undefined}>—</span> : <Delta n={r.dClicks} />}</td>
      </tr>)}</tbody>
    </table>{sorted.length > 500 && <div className="tiny dim" style={{ padding: 8 }}>Showing 500 of {fmt(sorted.length)} · filter to find the rest</div>}</div>
  );
}

function PerformanceView({ live }: { live?: Perf }) {
  const s = useStore();
  const sc = live ? true : s.connections.searchConsole;
  const d = useMemo(() => live ?? performance(s), [s, live]);
  const [picked, setMetric] = useState<Metric>("clicks");
  const metric: Metric = sc ? picked : "position";
  const [goalPct, setGoalPct] = useState(20); const [goalM, setGoalM] = useState<1 | 3>(3);
  const last = d.weeks.at(-1)!; const prev = d.weeks.at(-5)!;
  const monthClicks = d.month;
  const g = s.trafficGoal;
  const recs = (s.audit?.pages ?? []).filter((p) => auditGain(p) > 0).sort((a, b) => auditGain(b) - auditGain(a));
  const tile = (k: Metric, label: string, v: string, delta: number, unit = "") => {
    const off = !sc && k !== "position";
    return (
      <button className={`stat ptile${metric === k ? " on" : ""}`} disabled={off} onClick={() => setMetric(k)} title={off ? "Needs Search Console" : "vs 4 weeks ago"}>
        <span className="stl">{label}</span><span className="stv">{off ? "—" : v}</span>
        {!off && <span className={`stn ${(k === "position" ? delta < 0 : delta > 0) ? "good" : ""}`}>{delta > 0 ? "+" : ""}{k === "position" ? delta.toFixed(1) : fmt(Math.round(delta))}{unit}</span>}
      </button>
    );
  };
  return (
    <Shell>
      <PageHeader title="Performance" sub={`Last 16 weeks · ${d.tracked.length} keywords tracked`}
        actions={<Link className="btn" href="/activity">Activity log</Link>} />
      <SubTabs items={PERFORMANCE_TABS} />

      <Section>
        <div className="ptiles">
          {sc ? <>
            {tile("clicks", "Clicks / week", fmt(last.clicks), last.clicks - prev.clicks)}
            {tile("impressions", "Impressions / week", fmt(last.impressions), last.impressions - prev.impressions)}
            {tile("ctr", "CTR", `${last.ctr}%`, last.ctr - prev.ctr, " pts")}
          </> : <div className="stat ptile pconnect"><span className="stl">Clicks, impressions and CTR</span><span className="small dim">They come from Search Console</span><Link className="btn small" href="/connections#search-console">Connect Search Console</Link></div>}
          {tile("position", "Avg position", last.position.toFixed(1), last.position - prev.position)}
        </div>
        <div className="card"><div className="spread"><h2 className="cardh">{({ clicks: "Clicks", impressions: "Impressions", ctr: "CTR", position: "Average position" } as const)[metric]}</h2><span className="tiny dim" title="Dashed lines mark the week a page went live">16 weeks{metric === "position" ? " · higher on the chart is better" : ""}</span></div><Chart weeks={d.weeks} metric={metric} /></div>
      </Section>

      <BingSection site={s.context?.site ?? ""} />

      <Section title="To optimize" action={<Link href="/recommendations">All {recCount(s) + recs.length}</Link>}>
        {!s.audit || s.audit.state !== "done" ? <div className="small dim">Auditing your pages…</div> :
          <List>{recs.slice(0, 3).map((p) => <Row key={p.url} icon={<Glyph icon="flame" tint="var(--er)" />} title={p.title} meta={<>{p.keyword} · score {p.score} vs {p.topAvg}</>} right={<><span title="Could gain">+{fmt(auditGain(p))}/mo</span><button className="btn small" onClick={() => { const id = act.improveFromAudit(p.url, true); if (id) location.assign(`/content/${id}`); }}>Optimize</button></>} />)}</List>}
      </Section>

      <Section title="Overview" action={<Link href="/tools/rank-tracker">Tracked keywords</Link>}>
        <div className={sc ? "grid2" : ""}>
          {sc && <div className="card col" style={{ gap: 8 }}>
            <h2 className="cardh"><Tip text="A clicks target for the month or quarter, measured from Search Console">Traffic goal</Tip></h2>
            {g ? (() => { const target = Math.round(g.from * (1 + g.pct / 100)); const pct = Math.min(100, Math.round(((monthClicks - g.from) / Math.max(1, target - g.from)) * 100)); return <>
              <div className="small" title={`+${g.pct}% in ${g.months === 1 ? "a month" : "3 months"}, from ${fmt(g.from)} · set ${g.set}`}><b>{fmt(monthClicks)}</b> <span className="dim">/ {fmt(target)} clicks a month</span></div>
              <div className="obar" style={{ height: 8 }}><i style={{ width: `${Math.max(0, pct)}%`, background: "var(--ok)" }} /></div>
              <div className="tiny dim">{Math.max(0, pct)}% there</div>
              <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => act.setGoal(0, 3, 0)}>Remove goal</button></>; })() : <>
              <div className="row small">+<input aria-label="Goal percent" className="input" type="number" style={{ width: 70 }} value={goalPct} onChange={(e) => setGoalPct(Number(e.target.value))} />% clicks in <select aria-label="Goal month" className="input" style={{ width: 120 }} value={goalM} onChange={(e) => setGoalM(Number(e.target.value) as 1 | 3)}><option value={1}>a month</option><option value={3}>3 months</option></select></div>
              <div className="tiny dim">{fmt(monthClicks)} → {fmt(Math.round(monthClicks * (1 + goalPct / 100)))}</div>
              <button className="btn" style={{ alignSelf: "flex-start" }} disabled={goalPct <= 0} onClick={() => act.setGoal(goalPct, goalM, monthClicks)}>Set goal</button></>}
          </div>}
          <div className="card"><h2 className="cardh" style={{ marginBottom: 8 }}>Keywords by position <span className="dim" style={{ fontWeight: 400 }}>{d.tracked.length} tracked</span></h2>{(() => { const total = Math.max(1, d.tracked.length); const ranked = d.bands.reduce((n, b) => n + b.n, 0); return [...d.bands, { label: "Not ranked", n: total - ranked }].map((b) => <div key={b.label} className="row small" style={{ flexWrap: "nowrap", padding: "4px 0" }} title={`${b.n} of ${total} tracked keywords`}><span style={{ width: 80 }}>{b.label}</span><div className="obar grow" style={{ margin: 0, height: 8 }}><i style={{ width: `${(b.n / total) * 100}%`, background: b.label === "Not ranked" ? "var(--n300)" : undefined }} /></div><b style={{ width: 30, textAlign: "right" }}>{b.n}</b></div>); })()}</div>
        </div>
      </Section>

      <Section title={<span title="Clicks, last 4 weeks">Pages</span>} action={<Link href="/audit">Content audit</Link>}>
        {!sc ? <Empty icon="bars" title="No clicks yet" text="Clicks per page come from Search Console." action={<Link className="btn" href="/connections#search-console">Connect Search Console</Link>} /> : <PagesTable rows={d.pages} />}
      </Section>
    </Shell>
  );
}

type PRow = { url: string; clicks: number; change: number; pos: number | null; posChange: number };
function PagesTable({ rows }: { rows: PRow[] }) {
  const flat = rows.map((r) => { const pct = Math.round((r.change / Math.max(1, r.clicks - r.change)) * 100); return { ...r, pct, position: r.pos ?? 999, trend: trendOf(r.url + "p", r.clicks, pct).trend }; });
  const { sorted, Th } = useSort(flat, "change");
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="url">Page</Th><Th k="clicks" num tip="Clicks, last 4 weeks; line = 12 weeks">Clicks</Th><Th k="change" num tip="Change in clicks vs the 4 weeks before">Change</Th><Th k="position" num>Position</Th></tr></thead>
      <tbody>{sorted.map((r, i) => <tr key={r.url}>
        <td className="rank">{i + 1}</td>
        <td><span className="lnk">{r.url}</span></td>
        <td className="num"><span className="tcell"><Spark data={r.trend} tone={r.change < 0 ? "var(--er)" : "var(--acc)"} /><span className="sx-tv">{fmt(r.clicks)}<br /><Delta n={r.pct} pct /></span></span></td>
        <td className="num"><Delta n={r.change} /></td>
        <td className="num">{r.position === 999 ? <span className="dim">–</span> : <span className="sx-pos">{r.position}<Delta n={r.posChange} better="down" /></span>}</td>
      </tr>)}</tbody>
    </table></div>
  );
}
