"use client";
// Results: a range with the period before, revenue tiles first (pipeline, won, spend, cost per won deal), then
// website and search, where deals came from, and one weekly chart. Live reads /api/results (the warehouse, this
// company only); the demo runs Fernway's made-up rows through the same math. A source that isn't connected says
// "Connect X"; one still loading its history says so.
import "@/app/pages-results.css";
import Link from "next/link";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Shell } from "@/components/shell";
import { Empty, ErrorLine, PageHeader, Section, SkelChart, SkelTable, Status } from "@/components/ui";
import { Bar, Spark, useSort } from "@/components/datatable";
import { Icon } from "@/components/icons";
import { isLive } from "@/lib/mode";
import { change, dayLabel, money, NOT_RECORDED, RANGES, winRate, type DealSource, type Pair, type ResultsData, type ResultsRange, type SourceState, type Week } from "@/lib/results";
import { demoResults } from "@/lib/demo-lazy";

const nf = (v: number) => Math.round(v).toLocaleString("en-US");
const RANGE_WORDS: Record<ResultsRange, string> = { "7d": "7 days", "28d": "28 days", "30d": "30 days", "90d": "90 days", "12m": "12 months" };
// Series colors: the app's own tints, distinct and calm.
const PALETTE = ["#3d4ee6", "#0f8a5f", "#c2410c", "#7c3aed", "#0891b2", "#a16207", "#be185d", "#4d7c0f"];
const LINKEDIN = "#0a66c2", META = "#7c3aed", BING = "#0891b2", GADS = "#e37400";
const GREY = "var(--n300)";

export default function Results() {
  const [range, setRange] = useState<ResultsRange>("90d");
  const live = isLive();
  const [d, setD] = useState<ResultsData | null>(null);
  const [err, setErr] = useState("");
  const [tick, setTick] = useState(0);
  const demo = useMemo(() => (live ? null : demoResults(range)), [live, range]);
  useEffect(() => {
    if (!live) return; let on = true; setD(null); setErr("");
    fetch(`/api/results?range=${range}`, { cache: "no-store" })
      .then(async (r) => { const j = await r.json().catch(() => ({})); if (!on) return; if (r.ok) setD(j.data); else setErr(j.error ?? "Couldn't read your results."); })
      .catch(() => on && setErr("You're offline."));
    return () => { on = false; };
  }, [live, range, tick]);
  const data = demo ?? d;
  const chips = <div className="chips" role="group" aria-label="Range">{RANGES.map(([k, l]) => <button key={k} className={range === k ? "on" : ""} aria-pressed={range === k} onClick={() => setRange(k)}>{l}</button>)}</div>;
  const ask = `Looking at our results for the last ${RANGE_WORDS[range]}: which sources bring pipeline and won deals, is our ad spend paying back, and where should we move effort next?`;
  const actions = <>{chips}<Link className="btn" href={`/cmo?q=${encodeURIComponent(ask)}`} title="Opens AI CMO with this question ready to send"><Icon name="sparkles" size={14} />Ask AI CMO about this</Link></>;
  if (!data) return (
    <Shell>
      <PageHeader title="Results" sub="Reading your connected tools" actions={actions} />
      {err ? <ErrorLine onRetry={() => setTick(tick + 1)}>{err}</ErrorLine> : <div className="col" style={{ gap: 16 }}><SkelChart h={130} /><SkelTable rows={6} cols={6} /><SkelChart h={260} /></div>}
    </Shell>
  );
  return <Shell><ResultsView d={data} actions={actions} /></Shell>;
}

type ChartKey = "pipeline" | "spend" | "sessions" | "search";

function ResultsView({ d, actions }: { d: ResultsData; actions: ReactNode }) {
  const [chart, setChart] = useState<ChartKey>(d.crm || !(d.web || d.search || d.spend) ? "pipeline" : d.web ? "sessions" : d.search ? "search" : "spend");
  const S = d.sources;
  const year = d.start.slice(0, 4) !== d.end.slice(0, 4) || d.range === "12m";
  const sub = <span title={`Compared with ${dayLabel(d.prevStart, true)} – ${dayLabel(d.prevEnd, true)}`}>{dayLabel(d.start, year)} – {dayLabel(d.end, true)} · vs the {RANGE_WORDS[d.range]} before{d.demo ? " · Fernway demo data" : ""}</span>;
  const cur = d.crm?.currency ?? d.spend?.currency ?? null;
  const spark = (f: (w: Week) => number) => d.weeks.map(f);
  const won = d.crm?.won.now ?? 0;
  const perWon: Pair | null = d.comparable && d.spend && d.crm ? { now: d.crm.won.now ? d.spend.total.now / d.crm.won.now : 0, before: d.crm.won.before ? d.spend.total.before / d.crm.won.before : 0 } : null;
  const perSpend = d.comparable && d.spend && d.crm && d.spend.total.now ? d.crm.createdValue.now / d.spend.total.now : null;
  const wr = d.crm ? winRate(d.crm.won.now, d.crm.lost.now) : null;
  return (
    <>
      <PageHeader title="Results" sub={sub} actions={actions} />
      <SourceStrip s={S} />

      <Section>
        <div className="rs-tiles">
          {d.crm ? <Tile label="Pipeline created" tip="Value of deals created in your CRM in this period" value={money(d.crm.createdValue.now, d.crm.currency)} p={d.crm.createdValue}
            sub={`${nf(d.crm.created.now)} ${d.crm.created.now === 1 ? "deal" : "deals"}`} spark={spark((w) => w.createdValue)} on={chart === "pipeline"} pick={() => setChart("pipeline")} loading={S.crm.loading} />
            : <ConnectTile label="Pipeline and won deals" text="From your CRM" s={S.crm} />}
          {d.crm && <Tile label="Won" tip="Value of deals marked won in this period, by the day they closed" value={money(d.crm.wonValue.now, d.crm.currency)} p={d.crm.wonValue}
            sub={`${nf(won)} ${won === 1 ? "deal" : "deals"}${wr !== null ? ` · ${wr}% win rate` : ""}`} subTip="Win rate: won ÷ (won + lost), deals closed in this period" spark={spark((w) => w.wonValue)} on={chart === "pipeline"} pick={() => setChart("pipeline")} loading={S.crm.loading} />}
          {d.spend ? <Tile label="Ad spend" tip="What your ad accounts spent in this period" value={money(d.spend.total.now, d.spend.currency)} p={d.spend.total} neutral
            sub={(() => { const on = [S.google_ads.on && ["Google Ads", d.spend.gads], S.linkedin_ads.on && ["LinkedIn Ads", d.spend.linkedin], S.meta_ads.on && ["Meta Ads", d.spend.meta]].filter(Boolean) as [string, number][]; return on.map(([n, v]) => (on.length > 1 ? `${n} ${money(v, d.spend!.currency)}` : n)).join(" · "); })()}
            spark={spark((w) => w.linkedin + w.meta + w.gads)} on={chart === "spend"} pick={() => setChart("spend")} loading={S.linkedin_ads.loading || S.meta_ads.loading || S.google_ads.loading} />
            : <ConnectTile label="Ad spend" text="From Google Ads or LinkedIn Ads" s={S.google_ads} />}
          {d.crm && d.spend && (perWon ? <Tile label="Cost per won deal" tip="Ad spend ÷ deals won in this period" value={won ? money(perWon.now, cur) : "–"} p={perWon.before && won ? perWon : { now: 0, before: 0 }} better="down"
            sub={perSpend !== null ? `${money(perSpend, cur)} pipeline per ${money(1, cur)} spent` : undefined} subTip="Pipeline created ÷ ad spend" />
            : <div className="stat rs-tile"><span className="stl">Cost per won deal</span><span className="stv">–</span><span className="rs-sub" title="Deals and ads are in different currencies, so we don't divide one by the other">Deals and ads use different currencies</span></div>)}
          {d.web ? <Tile label="Website sessions" tip="Visits to your site, from Google Analytics" value={nf(d.web.sessions.now)} p={d.web.sessions}
            sub={`${nf(d.web.keyEvents.now)} key events`} subTip="Key events: the actions you count as conversions in Google Analytics, such as sign-ups" spark={spark((w) => Object.values(w.sessions).reduce((a, b) => a + b, 0))} on={chart === "sessions"} pick={() => setChart("sessions")} loading={S.analytics.loading} />
            : <ConnectTile label="Website sessions" text="From Google Analytics" s={S.analytics} />}
          {d.search ? <Tile label="Search clicks" tip={`Clicks from ${[S.search_console.on && "Google (Search Console)", S.bing.on && "Bing"].filter(Boolean).join(" and ")}${d.search.end ? ` · Search Console to ${dayLabel(d.search.end)}, its last synced day` : ""}`} value={nf(d.search.clicks.now)} p={d.search.clicks}
            sub={`${nf(d.search.impressions.now)} impressions`} spark={spark((w) => w.google + w.bing)} on={chart === "search"} pick={() => setChart("search")} loading={S.search_console.loading || S.bing.loading} />
            : <ConnectTile label="Search clicks" text="From Search Console" s={S.search_console} />}
        </div>
      </Section>

      <Section title={<span title="From your CRM's 'How did you hear about us' field, or its lead source when that's empty">Where deals came from</span>}
        action={d.crm && <Link className="small" href={S.crm.href}>{S.crm.name}</Link>}>
        {d.crm ? <Deals d={d} /> : <Empty icon="target" title="Connect your CRM" text="Deals, pipeline and where each deal came from." action={<div className="row" style={{ gap: 8, justifyContent: "center" }}><Link className="btn primary" href="/connections#zoho-crm">Connect Zoho CRM</Link><Link className="btn" href="/connections#hubspot">Connect HubSpot</Link></div>} />}
      </Section>

      <Section title="By week" action={<div className="chips" role="group" aria-label="Chart">{([["pipeline", "Pipeline"], ["spend", "Ad spend"], ["sessions", "Website sessions"], ["search", "Search clicks"]] as [ChartKey, string][]).map(([k, l]) => <button key={k} className={chart === k ? "on" : ""} aria-pressed={chart === k} onClick={() => setChart(k)}>{l}</button>)}</div>}>
        <WeekPanel d={d} k={chart} />
      </Section>
    </>
  );
}

const ago = (iso: string | null) => {
  if (!iso) return "not read yet";
  const m = Math.max(0, Math.round((Date.now() - Date.parse(iso)) / 60_000));
  return m < 60 ? `${m || 1} min ago` : m < 48 * 60 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} days ago`;
};
/** Where the numbers come from, and how fresh: one quiet line. */
function SourceStrip({ s }: { s: ResultsData["sources"] }) {
  const list = [s.crm, s.analytics, s.search_console, s.bing, s.google_ads, s.linkedin_ads, ...(s.meta_ads.on ? [s.meta_ads] : [])];
  return (
    <div className="rs-src" aria-label="Sources">
      {list.map((x) => (
        <Link key={x.name} href={x.href} className={!x.on ? "off" : x.failing ? "bad" : x.loading ? "warn" : ""}
          title={!x.on ? `Connect ${x.name}` : x.failing ? x.failing : x.loading ? "First read in progress: numbers will grow as history loads" : `Last read ${ago(x.lastSync)}`}>
          <i />{x.name}<span>{!x.on ? "· not connected" : x.failing ? "· sync failing" : x.loading ? "· first read in progress" : `· ${ago(x.lastSync)}`}</span>
        </Link>
      ))}
    </div>
  );
}

function Chg({ p, better = "up", neutral }: { p: Pair; better?: "up" | "down"; neutral?: boolean }) {
  const c = change(p);
  if (c === null) return <span className="rs-chg" title="Nothing in the period before to compare with">new</span>;
  if (!c) return <span className="rs-chg" title="Same as the period before">0%</span>;
  const good = neutral ? null : better === "up" ? c > 0 : c < 0;
  return <span className={`rs-chg ${good === null ? "" : good ? "good" : "bad"}`} title={`vs the period before: ${c > 0 ? "up" : "down"} ${Math.abs(c)}%`}>{c > 0 ? "▲" : "▼"}{Math.abs(c)}%</span>;
}

function Tile({ label, tip, value, p, sub, subTip, spark, on, pick, loading, better, neutral }: { label: string; tip: string; value: string; p: Pair; sub?: string; subTip?: string; spark?: number[]; on?: boolean; pick?: () => void; loading?: boolean; better?: "up" | "down"; neutral?: boolean }) {
  const body = <>
    <span className="rs-head"><span className="stl" title={tip}>{label}</span>{!loading && <Chg p={p} better={better} neutral={neutral} />}</span>
    <span className="stv">{value}</span>
    {sub && <span className="rs-sub" title={subTip}>{sub}</span>}
    {loading && <span className="rs-sub" title="Numbers will grow as the history loads"><Status tone="warn">First read in progress</Status></span>}
    {spark && spark.length > 1 && spark.some((v) => v > 0) && <span className="rs-spark"><Spark data={spark} w={84} h={26} /></span>}
  </>;
  return pick ? <button className={`stat rs-tile${on ? " on" : ""}`} onClick={pick} aria-pressed={on} title="Show by week">{body}</button> : <div className="stat rs-tile">{body}</div>;
}

function ConnectTile({ label, text, s }: { label: string; text: string; s: SourceState }) {
  return <div className="stat rs-tile connect"><span className="stl">{label}</span><span className="small dim">{text}</span><Link className="btn small" href={s.href}>{s.name === "CRM" ? "Connect your CRM" : `Connect ${s.name}`}</Link></div>;
}

/** Loading or failing, said once above a section's numbers. */
function SourceNote({ s }: { s: SourceState }) {
  if (s.failing) return <div className="rs-note"><Status tone="bad">{s.name} sync failing</Status><span>{s.failing}</span><Link href={s.href}>Fix in Connections</Link></div>;
  if (s.loading) return <div className="rs-note"><Status tone="warn">First read in progress</Status><span>{s.name}'s history is still loading; numbers will grow</span></div>;
  return null;
}

type DRow = DealSource & { winRate: number };
function Deals({ d }: { d: ResultsData }) {
  const c = d.crm!; const cur = c.currency;
  const rows: DRow[] = c.bySource.map((r) => ({ ...r, winRate: winRate(r.won, r.lost) ?? -1 }));
  const { sorted, Th } = useSort(rows, "wonValue");
  const color = new Map(c.bySource.map((r, i) => [r.source, r.source === NOT_RECORDED ? GREY : PALETTE[i % PALETTE.length]!]));
  const maxP = Math.max(1, ...rows.map((r) => r.createdValue)), maxW = Math.max(1, ...rows.map((r) => r.wonValue));
  const share = c.bySource.filter((r) => r.wonValue > 0);
  const totWon = c.wonValue.now, wr = winRate(c.won.now, c.lost.now);
  if (!rows.length) return <><SourceNote s={d.sources.crm} /><Empty icon="target" title={`No deals created or closed in the last ${RANGE_WORDS[d.range]}`} text="Try a longer range." /></>;
  return (
    <div className="rs-deals">
      <SourceNote s={d.sources.crm} />
      {share.length > 0 && <div className="card" style={{ marginBottom: 12 }}>
        <div className="spread"><h2 className="cardh">Won value by source</h2><span className="tiny dim">{money(totWon, cur)} from {nf(c.won.now)} won {c.won.now === 1 ? "deal" : "deals"}</span></div>
        <div className="rs-share" style={{ marginTop: 10 }} role="img" aria-label="Share of won value by source">{share.map((r) => <i key={r.source} style={{ flex: r.wonValue, background: color.get(r.source) }} title={`${r.source}: ${money(r.wonValue, cur)} (${Math.round((r.wonValue / Math.max(1, totWon)) * 100)}%)`} />)}</div>
        <div className="rs-legend">{share.map((r) => <span key={r.source}><i style={{ background: color.get(r.source) }} />{r.source} <b>{Math.round((r.wonValue / Math.max(1, totWon)) * 100)}%</b></span>)}</div>
      </div>}
      <div className="tcard"><table className="dt ah">
        <thead><tr><Th k="source">Source</Th><Th k="created" num tip="Deals created in this period">Created</Th><Th k="createdValue" num tip="Value of deals created in this period">Pipeline</Th><Th k="won" num tip="Deals won in this period">Won</Th><Th k="wonValue" num tip="Value of deals won in this period">Won value</Th><Th k="winRate" num tip="Won ÷ (won + lost), deals closed in this period">Win rate</Th></tr></thead>
        <tbody>{sorted.map((r) => <tr key={r.source}>
          <td><span className="rs-dot" style={{ background: color.get(r.source) }} />{r.source === NOT_RECORDED ? <span className="dim" title="The deal has no 'How did you hear about us' or lead source in the CRM">{r.source}</span> : r.source}</td>
          <td className="num">{nf(r.created)}</td>
          <td className="num"><Bar v={r.createdValue} max={maxP} label={money(r.createdValue, cur)} /></td>
          <td className="num">{nf(r.won)}</td>
          <td className="num"><Bar v={r.wonValue} max={maxW} label={money(r.wonValue, cur)} /></td>
          <td className="num">{r.winRate < 0 ? <span className="dim" title="No deals from this source closed in this period">–</span> : `${r.winRate}%`}</td>
        </tr>)}</tbody>
        <tfoot><tr><td>Total</td><td className="num">{nf(c.created.now)}</td><td className="num">{money(c.createdValue.now, cur)}</td><td className="num">{nf(c.won.now)}</td><td className="num">{money(c.wonValue.now, cur)}</td><td className="num">{wr === null ? "–" : `${wr}%`}</td></tr></tfoot>
      </table></div>
      {c.otherCurrency > 0 && <p className="tiny dim" style={{ marginTop: 8 }}>{nf(c.otherCurrency)} {c.otherCurrency === 1 ? "deal is" : "deals are"} in another currency: counted, not added to the values</p>}
      {c.visited && c.won.now > 0 && <div className="rs-visited"><span className="ic"><Icon name="radar" size={16} /></span><span><b>{nf(c.visited.won)} of {nf(c.won.now)}</b> won deals ({money(c.visited.wonValue, cur)}) came from accounts that visited your site or clicked an ad before the deal opened · <span className="dim">{nf(c.visited.created)} of {nf(c.created.now)} new deals did too</span></span></div>}
    </div>
  );
}

type Series = { name: string; color: string; values: number[] };
const noteOf = (...ss: SourceState[]) => ss.find((s) => s.on && s.failing) ?? ss.find((s) => s.on && s.loading) ?? null;
function WeekPanel({ d, k }: { d: ResultsData; k: ChartKey }) {
  const S = d.sources;
  const need: Record<ChartKey, [boolean, SourceState, string]> = {
    pipeline: [!!d.crm, S.crm, "Pipeline by week comes from your CRM"],
    spend: [!!d.spend, S.google_ads, "Spend by week comes from your ad accounts"],
    sessions: [!!d.web, S.analytics, "Sessions by channel come from Google Analytics"],
    search: [!!d.search, S.search_console, "Search clicks come from Search Console and Bing"],
  };
  const [ok, src, why] = need[k];
  if (!ok) return <Empty icon="plug" title={`Connect ${src.name}`} text={why} action={<Link className="btn primary" href={src.href}>Connect {src.name}</Link>} />;
  const cur = k === "pipeline" ? d.crm?.currency ?? null : d.spend?.currency ?? null;
  const W = d.weeks;
  let series: Series[] = []; let isMoney = false; let note: SourceState | null = null; let stacked = false;
  if (k === "pipeline") { isMoney = true; note = S.crm; series = [{ name: "Pipeline created", color: PALETTE[0]!, values: W.map((w) => w.createdValue) }, { name: "Won", color: PALETTE[1]!, values: W.map((w) => w.wonValue) }]; }
  if (k === "spend") { isMoney = true; note = noteOf(S.google_ads, S.linkedin_ads, S.meta_ads); series = [...(S.google_ads.on ? [{ name: "Google Ads", color: GADS, values: W.map((w) => w.gads) }] : []), ...(S.linkedin_ads.on ? [{ name: "LinkedIn Ads", color: LINKEDIN, values: W.map((w) => w.linkedin) }] : []), ...(S.meta_ads.on ? [{ name: "Meta Ads", color: META, values: W.map((w) => w.meta) }] : [])]; stacked = true; }
  if (k === "sessions") { note = S.analytics; series = d.web!.channels.map((ch, i) => ({ name: ch, color: ch === "Other" ? GREY : PALETTE[i % PALETTE.length]!, values: W.map((w) => w.sessions[ch] ?? 0) })); }
  if (k === "search") { note = noteOf(S.search_console, S.bing); series = [...(S.search_console.on ? [{ name: "Google", color: PALETTE[0]!, values: W.map((w) => w.google) }] : []), ...(S.bing.on ? [{ name: "Bing", color: BING, values: W.map((w) => w.bing) }] : [])]; stacked = true; }
  const fmtV = (v: number) => (isMoney ? money(v, cur) : nf(v));
  return (
    <div className="card">
      {note && <SourceNote s={note} />}
      <div className="rs-charthead">
        <div className="rs-legend" style={{ marginTop: 0 }}>{series.map((s) => <span key={s.name}><i style={{ background: s.color }} />{s.name}</span>)}</div>
        <span className="tiny dim" title="Whole weeks ending on the last day of the range; hover a week for its numbers">{W.length} weeks · {k === "pipeline" ? "by the day deals were created or won" : stacked ? "stacked" : "one line per channel"}</span>
      </div>
      {series.some((s) => s.values.some((v) => v > 0)) ? <WeekChart weeks={W} series={series} fmtV={fmtV} stacked={stacked} bars={k === "pipeline"} /> : <div className="small dim" style={{ padding: "24px 0" }}>Nothing in these weeks yet</div>}
    </div>
  );
}

/** Weekly lines (or grouped bars for deals), with a hover that lists each series for that week. Same drawing as
 *  Performance's chart (app/rankings): hairline grid, three ticks, about ten dates. */
function WeekChart({ weeks, series, fmtV, stacked, bars }: { weeks: Week[]; series: Series[]; fmtV: (v: number) => string; stacked?: boolean; bars?: boolean }) {
  const [hoverAt, setHover] = useState<number | null>(null);
  const hover = hoverAt !== null && hoverAt < weeks.length ? hoverAt : null;   // a shorter range leaves no stale week
  const Wd = 1100, H = 260, L = 64, R = 20, T = 16, B = 26;
  const n = weeks.length;
  // Stacked: each series sits on the ones before it.
  const tops = series.map((_, si) => weeks.map((_, i) => (stacked ? series.slice(0, si + 1).reduce((a, s) => a + s.values[i]!, 0) : series[si]!.values[i]!)));
  const max = Math.max(1, ...tops.flat());
  const nice = (() => { const p = Math.pow(10, Math.floor(Math.log10(max))); const m = max / p; return ([1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10].find((x) => m <= x) ?? 10) * p; })();
  const step = (Wd - L - R) / n;
  const x = (i: number) => L + step * i + step / 2;
  const y = (v: number) => H - B - (v / nice) * (H - T - B);
  const ticks = [0, nice / 2, nice];
  const every = Math.max(1, Math.ceil(n / 10));
  const bw = Math.min(18, (step - 6) / series.length);
  return (
    <div className="rs-chart" onMouseLeave={() => setHover(null)}>
      <svg viewBox={`0 0 ${Wd} ${H}`} role="img" aria-label={`By week: ${series.map((s) => s.name).join(", ")}`}>
        {ticks.map((t) => <g key={t}><line x1={L} x2={Wd - R} y1={y(t)} y2={y(t)} stroke="var(--n150)" /><text x={L - 8} y={y(t) + 4} fontSize={11} textAnchor="end" fill="var(--n400)">{fmtV(t)}</text></g>)}
        {hover !== null && <rect x={L + step * hover} y={T} width={step} height={H - T - B} fill="var(--n100)" opacity={0.7} />}
        {bars ? series.map((s, si) => s.values.map((v, i) => v > 0 && <rect key={`${si}-${i}`} x={x(i) - (bw * series.length) / 2 + si * bw} y={y(v)} width={Math.max(2, bw - 2)} height={H - B - y(v)} rx={2} fill={s.color} />))
          : [...series].map((s, si) => {
            const pts = tops[si]!.map((v, i) => `${x(i)},${y(v)}`).join(" ");
            const base = stacked && si > 0 ? tops[si - 1]!.map((v, i) => `${x(i)},${y(v)}`).reverse().join(" ") : `${x(n - 1)},${H - B} ${x(0)},${H - B}`;
            return <g key={s.name}>
              {stacked && <polygon points={`${pts} ${base}`} fill={s.color} opacity={0.14} />}
              <polyline points={pts} fill="none" stroke={s.color} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
              {hover !== null && <circle cx={x(hover)} cy={y(tops[si]![hover]!)} r={3.5} fill={s.color} />}
            </g>;
          })}
        {weeks.map((w, i) => (n - 1 - i) % every === 0 ? <text key={w.start} x={x(i)} y={H - 6} fontSize={11} textAnchor="middle" fill="var(--n400)">{dayLabel(w.start)}</text> : null)}
        {weeks.map((w, i) => <rect key={`h${w.start}`} x={L + step * i} y={T} width={step} height={H - T - B} fill="transparent" onMouseEnter={() => setHover(i)} />)}
      </svg>
      {hover !== null && (() => {
        const w = weeks[hover]!; const endD = new Date(Date.parse(`${w.start}T00:00:00Z`) + 6 * 86_400_000).toISOString().slice(0, 10);
        const left = ((L + step * hover + step / 2) / Wd) * 100;
        return <div className="rs-tip" style={left > 60 ? { right: `${100 - left + 2}%` } : { left: `${left + 2}%` }}>
          <b>{dayLabel(w.start)} – {dayLabel(endD)}</b>
          {series.map((s) => <div key={s.name}><span><i style={{ background: s.color }} />{s.name}</span>{fmtV(s.values[hover]!)}</div>)}
          {series.length > 1 && stacked && <div style={{ borderTop: "1px solid var(--n150)", marginTop: 4, paddingTop: 4 }}><span>Total</span>{fmtV(series.reduce((a, s) => a + s.values[hover]!, 0))}</div>}
        </div>;
      })()}
    </div>
  );
}
