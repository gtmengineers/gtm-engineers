"use client";
// One site explored: Overview · Keywords · Top pages · Site structure · Backlinks · Keyword gap (vs you) · AI answers.
// Anything worth going after can be added to your map in one click.
import { ENGINES } from "@/lib/search-kit";
import { isLive } from "@/lib/mode";
import Link from "next/link";
import { useParams } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { fmt, Shell, Tip } from "@/components/shell";
import { TrafficChart } from "@/components/charts";
import { Icon } from "@/components/icons";
import { explore, nameOf, type KwRow } from "@/lib/competitors";
import { OutreachModal } from "@/components/outreach";
import { downloadCsv } from "@/lib/csv";
import { act, READ_STEPS, readingStep, useStore } from "@/lib/store";
import { Empty, ErrorLine, Glyph, PageHeader, Section, SkelChart, SkelStrip, SkelTable, Stat, Stats, StepLine, Working } from "@/components/ui";
import { Bar, Delta, Favicon, MetricStrip, Ring, useSort } from "@/components/datatable";
import { ChangeFeed, useWatch } from "@/components/watch";
import { forSearch } from "@/lib/watch";
import { StructureTab } from "@/components/site-structure";
import { CompetitorPage } from "@/components/competitor-page";

type Tab = "overview" | "keywords" | "pages" | "structure" | "links" | "gap" | "ai" | "changes";
const TAB_KEYS: Tab[] = ["overview", "keywords", "pages", "structure", "links", "gap", "ai", "changes"];
// ?tab= opens a tab (the new app's competitor page shows Backlinks, Keyword gap and AI answers from here, 14 Dec).
const tabFromUrl = (): Tab | null => { if (typeof window === "undefined") return null; const t = new URLSearchParams(window.location.search).get("tab") as Tab | null; return t && TAB_KEYS.includes(t) ? t : null; };

export default function Explorer() {
  const { domain } = useParams<{ domain: string }>();
  // Live: no made-up traffic or keywords. The live explorer has Site structure; traffic, keywords and top
  // pages for each competitor are on Competitors.
  return isLive() ? <ExplorerLive domain={domain} /> : <ExplorerDemo domain={domain} />;
}

function ExplorerLive({ domain }: { domain: string }) {
  return <CompetitorPage domain={domain} />;
}

function ExplorerDemo({ domain }: { domain: string }) {
  const s = useStore();
  const [tab, setTab] = useState<Tab>("overview");
  useEffect(() => { const t = tabFromUrl(); if (t) setTab(t); }, []);
  const [q, setQ] = useState(""); const [draft, setDraft] = useState<string | null>(null); const [posMax, setPosMax] = useState(100); const [minVol, setMinVol] = useState(0);
  const x = useMemo(() => explore(s, domain), [s, domain]);
  const me = useMemo(() => explore(s, s.context?.site ?? "fernway.io"), [s]);
  const planned = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => p.keyword));
  const brand = (r: KwRow) => r.keyword.startsWith(nameOf(domain).toLowerCase());
  const notFit = new Set(s.candidates.filter((c) => c.section === "notfor").map((c) => c.keyword));
  const gap = x.mine ? [] : x.rows.filter((r) => !brand(r) && !notFit.has(r.keyword) && r.pos <= 20 && (r.you == null || r.you > r.pos)).sort((a, b) => Number(s.candidates.some((c) => c.keyword === a.keyword && c.section === "notfor")) - Number(s.candidates.some((c) => c.keyword === b.keyword && c.section === "notfor")) || b.traffic - a.traffic);
  const addBtn = (r: KwRow) => notFit.has(r.keyword) ? <span className="tiny dim">Not for you</span> : planned.has(r.keyword) ? <span className="tiny dim">In plan</span> : brand(r) ? <span className="tiny dim">Their brand</span> : <button className="btn small" onClick={() => { const c = s.candidates.find((x) => x.keyword === r.keyword); if (c) act.planKeywords([c.id]); else act.planIdea(r.keyword, r.topic ?? "t-cm", r.volume, r.kd, domain, r.pos, 2); }}>Add to plan</button>;
  // Website changes from the workspace watch: pricing, home, new and rewritten pages.
  const watch = useWatch(); const siteChanges = watch.changes.filter((y) => y.domain === domain && forSearch(y));
  const filtered = x.rows.filter((r) => r.pos <= posMax && r.volume >= minVol && r.keyword.includes(q.toLowerCase()));
  const tabs: [Tab, string][] = [["overview", "Overview"], ["keywords", "Keywords"], ["pages", "Top pages"], ...(x.mine ? [] : [["structure", "Site structure"] as [Tab, string]]), ["links", "Backlinks"], ...(x.mine ? [] : [["gap", `Keyword gap ${gap.length}`] as [Tab, string]]), ["ai", "AI answers"], ...(x.mine ? [] : [["changes", `Changes ${siteChanges.length}`] as [Tab, string]])];
  // Still being read after you added it: what's in, what's next, and skeletons in place of the numbers.
  const c = s.competitors.find((y) => y.domain === domain);
  const [, tick] = useState(0); useEffect(() => { if (!c?.reading || c.reading.failed) return; const t = setInterval(() => tick((n) => n + 1), 500); return () => clearInterval(t); }, [c?.reading]); // local-only
  if (c?.reading) { const step = readingStep(c); return (
    <Shell>
      <PageHeader back={["/competitors", "Competitors"]} icon={<Favicon domain={domain} size={32} />} title={nameOf(domain)} sub={domain} />
      {c.reading.failed ? <ErrorLine onRetry={() => act.retryCompetitor(domain)}>Couldn't read {domain}. Check the address, or try again.</ErrorLine> : <>
        <Working>Reading {domain} · usually under a minute <StepLine steps={READ_STEPS.map((l, k) => [l, k < step ? "done" : k === step ? "run" : "wait"] as [string, "done" | "run" | "wait"])} /></Working>
        <SkelStrip n={6} />
        <Section title="Organic traffic"><SkelChart h={240} /></Section>
        <Section title="Keywords"><SkelTable rows={6} cols={6} /></Section>
      </>}
    </Shell>
  ); }
  return (
    <Shell>
      <PageHeader back={["/competitors", "Competitors"]} icon={<span className="row" style={{ gap: 12, flexWrap: "nowrap" }}><Favicon domain={x.domain} size={32} /></span>} title={<>{nameOf(x.domain)}{x.mine ? <span className="tag acc" style={{ marginLeft: 8, verticalAlign: 4 }}>You</span> : null}</>}
        sub={<>{x.domain} · in {x.ai.length} of {s.prompts.length * ENGINES.length} AI answers</>} actions={<Link className="btn" href={`/competitors/compare`}>Compare</Link>} />
      <div className="rbar"><div className="tabs">{tabs.map(([k, l]) => { const [name, n] = l.split(/ (?=\d+$)/); return <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{name} {n && <span className="dim">{n}</span>}</button>; })}</div></div>

        {tab === "overview" && <>
          {!x.mine && gap.length > 0 && <div className="cxnote"><Glyph icon="target" /><span className="grow"><b>Beats you on {gap.length} searches</b><span className="dim"> · top 20 · about {fmt(gap.reduce((n, r) => n + r.traffic, 0))} visits a month to them</span></span><button className="btn small primary" onClick={() => setTab("gap")}>See keyword gap</button></div>}
          <div className="cxstrip"><MetricStrip items={[
            { label: "Strength", value: <Ring n={x.strength} size={34} />, sub: x.mine ? "From 0 to 100" : `You ${me.strength}` },
            { label: "Ref. domains", value: fmt(x.refDomains), sub: x.mine ? undefined : `You ${fmt(me.refDomains)}` },
            { label: "Keywords", value: fmt(x.keywords), sub: x.mine ? undefined : `You ${fmt(me.keywords)}` },
            { label: "Traffic / mo", value: fmt(x.traffic), spark: x.history.map((h) => h.traffic), sub: <><Delta n={Math.round(((x.history.at(-1)!.traffic - x.history[0]!.traffic) / Math.max(1, x.history[0]!.traffic)) * 100)} pct /> 12 months</> },
            { label: "Traffic value", value: `$${fmt(x.value)}`, sub: x.mine ? undefined : `You $${fmt(me.value)}` },
            { label: "AI answers", value: x.ai.length, sub: `of ${s.prompts.length * ENGINES.length}` },
          ]} /></div>
          <div className="cxgrid">
            <div className="col" style={{ gap: 16, minWidth: 0 }}>
              <div className="card cxcard">
                <div className="cxhead"><h3>Organic traffic</h3><span className="tiny dim">12 months{!x.mine && <> · <span style={{ color: "var(--acc)" }}>━</span> {nameOf(x.domain)} · <span style={{ color: "var(--n500)" }}>━</span> you</>}</span></div>
                <TrafficChart data={x.history} other={x.mine ? undefined : me.history} h={190} w={900} />
              </div>
              <PositionDist label={nameOf(x.domain)} buckets={x.buckets} you={x.mine ? undefined : me.buckets} onOpen={() => setTab("keywords")} />
            </div>
            <div className="card cxcard cxtop">
              <div className="cxhead"><h3>Top pages</h3><span className="tiny dim">by traffic · {x.pages.length} pages</span></div>
              <table className="dt ah cxpages"><thead><tr><th>Page</th><th className="num">Traffic</th><th className="num">KWs</th></tr></thead>
                <tbody>{(() => { const tot = x.pages.reduce((n, p) => n + p.traffic, 0) || 1; return x.pages.slice(0, 7).map((p) => (
                  <tr key={p.url}>
                    <td><a className="lnk cxurl" href={`https://${x.domain}${p.url}`} target="_blank" rel="noreferrer" title={`${x.domain}${p.url}`}>{p.url === "/" ? "Home page" : p.url}</a><span className="cxkw" title="Brings the most traffic">{p.top}</span></td>
                    <td className="num"><Bar v={p.traffic} max={x.pages[0]!.traffic} label={<>{fmt(p.traffic)} <span className="dim">{Math.round((p.traffic / tot) * 100)}%</span></>} /></td>
                    <td className="num">{fmt(p.keywords)}</td>
                  </tr>)); })()}</tbody></table>
              <button className="btn cxall" onClick={() => setTab("pages")}>See all {x.pages.length} top pages<Icon name="chevron" size={14} /></button>
            </div>
          </div>
        </>}

        {tab === "keywords" && <>
          <div className="rbar"><div className="row"><input aria-label="Filter keywords" className="input" style={{ width: 260 }} placeholder="Filter keywords" value={q} onChange={(e) => setQ(e.target.value)} /><select aria-label="Positions" className="input" style={{ width: 160 }} value={posMax} onChange={(e) => setPosMax(Number(e.target.value))}><option value={100}>Any position</option><option value={3}>Top 3</option><option value={10}>Top 10</option><option value={20}>Top 20</option></select><select aria-label="Minimum search volume" className="input" style={{ width: 180 }} value={minVol} onChange={(e) => setMinVol(Number(e.target.value))}><option value={0}>Any volume</option><option value={500}>500+ searches/mo</option><option value={1000}>1,000+ searches/mo</option></select></div><div className="row"><span className="tiny dim">{filtered.length} of {fmt(x.keywords)}</span><button className="btn ghost small" onClick={() => downloadCsv(`${x.domain}-keywords`, ["Keyword", "Position", "Change", "Searches/mo", "Difficulty", "Traffic", "URL", "You"], filtered.map((r) => [r.keyword, r.pos, r.change, r.volume, r.kd, r.traffic, r.url, r.you ?? ""]))}>Export CSV</button></div></div>
          <div className="tcard"><table className="dt ah"><thead><tr><th>Keyword</th><th className="num">Position</th><th className="num"><Tip text="Change in the last 4 weeks">Change</Tip></th><th className="num">SV</th><th className="num">KD</th><th className="num"><Tip text="Estimated monthly visits it gets from this keyword">Traffic</Tip></th><th>URL</th><th>SERP features</th>{!x.mine && <th className="num">You</th>}<th /></tr></thead>
            <tbody>{filtered.map((r) => <tr key={r.keyword}><td><span className="lnk">{r.keyword}</span></td><td className="num">{r.pos}</td><td className="num"><Delta n={r.change} /></td><td className="num">{fmt(r.volume)}</td><td className="num"><span className={`kd ${r.kd < 30 ? "e" : r.kd < 50 ? "m" : r.kd < 70 ? "h" : "vh"}`}>{r.kd}</span></td><td className="num">{fmt(r.traffic)}</td><td className="small dim">{r.url}</td><td><span className="serpf">{r.features.map((f) => <span key={f}>{f}</span>)}</span></td>{!x.mine && <td className="num">{r.you ? `#${r.you}` : "—"}</td>}<td>{!x.mine && addBtn(r)}</td></tr>)}</tbody></table></div>
        </>}

        {tab === "pages" && <div className="tcard"><table className="dt ah"><thead><tr><th>Page</th><th className="num">Traffic/mo</th><th className="num">Keywords</th><th>Top keyword</th><th className="num">Referring domains</th><th /></tr></thead>
          <tbody>{x.pages.map((p) => { const r = x.rows.find((y) => y.keyword === p.top); return <tr key={p.url}><td><span className="lnk">{p.url}</span><div className="sub">{x.domain}</div></td><td className="num">{fmt(p.traffic)}</td><td className="num">{fmt(p.keywords)}</td><td className="small">{p.top}</td><td className="num">{fmt(p.refDomains)}</td><td>{!x.mine && r && addBtn(r)}</td></tr>; })}</tbody></table></div>}

        {tab === "structure" && <StructureTab domain={x.domain} />}

        {tab === "links" && <>
          <div className="cnote"><Stats><Stat label="Ref. domains" value={fmt(x.refDomains)} /><Stat label="New, 30 days" value={x.links.filter((l) => l.state === "new").length} /><Stat label="Lost, 30 days" value={x.links.filter((l) => l.state === "lost").length} /></Stats></div>
          <div className="tcard scrollx"><table className="dt ah"><thead><tr><th>Linking site</th><th className="num">Strength</th><th>Anchor text</th><th>Links to</th><th>First seen</th><th><span title={`“No” = links to ${nameOf(x.domain)} but not to you: the first to ask for a link`}>Links to you</span></th><th title="New or lost in the last 30 days">Status</th><th /></tr></thead>
            <tbody>{x.links.map((l) => <tr key={l.from}><td><span className="site"><Favicon domain={l.from} /><span className="lnk">{l.from}</span></span></td><td className="num"><Ring n={l.strength} size={26} /></td><td className="small">{l.anchor}</td><td className="small dim clipcell" title={l.to}>{l.to}</td><td className="small dim">{l.seen}</td><td>{["g2.com", "capterra.com"].includes(l.from) ? <span className="tag good">Yes</span> : <span className="tag mute">No</span>}</td><td><span className={`tag ${l.state === "new" ? "good" : l.state === "lost" ? "bad" : "mute"}`}>{l.state[0]!.toUpperCase() + l.state.slice(1)}</span></td><td>{!x.mine && !["g2.com", "capterra.com"].includes(l.from) && <button className="btn small" onClick={() => { act.draftOutreach(l.from, nameOf(x.domain)); setDraft(l.from); }}>{s.outreach?.some((o) => o.domain === l.from) ? "Open draft" : "Outreach"}</button>}</td></tr>)}</tbody></table></div>
        </>}

        {tab === "gap" && <>
          {gap.length === 0 ? <Empty icon="check2" title="No gap" text="You're level or ahead on every search they rank for." /> : <GapTable rows={gap} them={nameOf(x.domain)} add={addBtn} />}

        </>}

        {tab === "ai" && <div className="tcard"><table className="dt ah"><thead><tr><th>Question</th><th>Assistant</th><th>{x.mine ? "Cited" : "Cites them"}</th></tr></thead>
          <tbody>{x.ai.map((a, i) => <tr key={i}><td className="small">{a.question}</td><td className="small">{a.engine}</td><td>{x.mine ? <span className="tag good">cited {a.cited}/3</span> : <span className="tag acc">yes</span>}</td></tr>)}
            {x.ai.length === 0 && <tr><td colSpan={3} className="small dim" style={{ padding: 16 }}>Not cited this week.</td></tr>}</tbody></table></div>}
        {tab === "changes" && <Section title="Website changes" flush action={<Link href={`/competitors/${domain}?tab=changes`} className="small">All changes</Link>}><ChangeFeed changes={siteChanges} now={watch.now} showName={false} empty={<Empty icon="check2" title="No website changes" text="Checked daily" />} /></Section>}
      {draft && <OutreachModal domain={draft} onClose={() => setDraft(null)} />}
    </Shell>
  );
}

/** Keywords by position as one distribution bar, with you underneath. */
const DIST = ["var(--acc)", "color-mix(in srgb, var(--acc) 72%, #fff)", "color-mix(in srgb, var(--acc) 48%, #fff)", "color-mix(in srgb, var(--acc) 26%, #fff)", "var(--n150)"];
function PositionDist({ label, buckets, you, onOpen }: { label: string; buckets: { label: string; n: number }[]; you?: { label: string; n: number }[]; onOpen: () => void }) {
  const bar = (b: { label: string; n: number }[]) => { const t = b.reduce((n, x) => n + x.n, 0) || 1; return <div className="cxdist" title={b.map((x) => `#${x.label}: ${fmt(x.n)}`).join(" · ")}>{b.map((x, i) => <i key={x.label} style={{ width: `${(x.n / t) * 100}%`, background: DIST[i] }} />)}</div>; };
  const top10 = (b: { label: string; n: number }[]) => b.slice(0, 2).reduce((n, x) => n + x.n, 0);
  return (
    <div className="card cxcard">
      <div className="cxhead"><h3>Keywords by position</h3><button className="btn ghost small" onClick={onOpen}>See keywords</button></div>
      <div className="cxrow"><span className="cxwho">{label}</span>{bar(buckets)}<b className="cxn">{fmt(top10(buckets))} <span className="dim">in top 10</span></b></div>
      {you && <div className="cxrow"><span className="cxwho dim">You</span>{bar(you)}<b className="cxn">{fmt(top10(you))} <span className="dim">in top 10</span></b></div>}
      <div className="cxleg">{buckets.map((x, i) => <span key={x.label}><i style={{ background: DIST[i] }} />#{x.label} <b>{fmt(x.n)}</b></span>)}</div>
    </div>
  );
}

/** Keyword gap, sortable like every other data table. */
function GapTable<R extends { keyword: string; volume: number; kd: number; pos: number; you?: number | null; traffic: number }>({ rows, them, add }: { rows: R[]; them: string; add: (r: R) => React.ReactNode }) {
  const { sorted, Th } = useSort(rows.map((r) => ({ ...r, youN: r.you ?? 999 })), "traffic");
  return (
    <div className="tcard"><table className="dt ah"><thead><tr><Th k="keyword">Keyword</Th><Th k="volume" num>SV</Th><Th k="kd" num>KD</Th><Th k="pos" num>{them}</Th><Th k="youN" num>You</Th><Th k="traffic" num>Their traffic</Th><th /></tr></thead>
      <tbody>{sorted.map((r) => <tr key={r.keyword} className="hoverx"><td><span className="lnk">{r.keyword}</span></td><td className="num">{fmt(r.volume)}</td><td className="num"><span className={`kd ${r.kd < 30 ? "e" : r.kd < 50 ? "m" : r.kd < 70 ? "h" : "vh"}`}>{r.kd}</span></td><td className="num">#{r.pos}</td><td className="num">{r.you ? `#${r.you}` : <span className="dim">–</span>}</td><td className="num">{fmt(r.traffic)}</td><td>{add(r)}</td></tr>)}</tbody></table></div>
  );
}
