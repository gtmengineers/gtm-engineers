"use client";
// Competitors: you and each competitor side by side, then a full explorer per site.
import { ENGINES } from "@/lib/search-kit";
import { isLive } from "@/lib/mode";
import Link from "next/link";
import { useEffect, useMemo, useState } from "react";
import { aiVisibility } from "@/lib/aivis";
import { useVis } from "@/lib/use-vis";
import { demoResearch } from "@/lib/demo-lazy";
import { fmt, Shell } from "@/components/shell";
import { explore, nameOf } from "@/lib/competitors";
import { act, READ_STEPS, readingStep, useStore } from "@/lib/store";
import { Icon } from "@/components/icons";
import { Empty, PageHeader, Section, Skel, StepLine } from "@/components/ui";
import { Bar, Delta, Favicon, Ring, Spark, useSort } from "@/components/datatable";
import { ChangeFeed, useWatch } from "@/components/watch";
import { forSearch } from "@/lib/watch";
import { charge, refundCharge, settleCharge } from "@/components/credits";
import { CompetitorsLive } from "@/components/competitors-live";
import { ScheduleAsk } from "@/components/schedule-ask";

export default function Competitors() {
  return isLive() ? <CompetitorsLive /> : <CompetitorsDemo />;
}

function CompetitorsDemo() {
  const s = useStore();
  const [add, setAdd] = useState(""); const [tab, setTab] = useState<"google" | "ai">("google"); const [err, setErr] = useState("");
  // While a competitor is being read, redraw twice a second so its steps fill in.
  const reading = s.competitors.some((c) => c.reading && !c.reading.failed) || (!!s.removedCompetitor && Date.now() - (s.removedCompetitor.at ?? 0) < 10500);
  const [, tick] = useState(0); useEffect(() => { if (!reading) return; const t = setInterval(() => tick((n) => n + 1), 500); return () => clearInterval(t); }, [reading]); // local-only
  const [adding, setAdding] = useState(false);
  // From More tools: /competitors?add=<website> opens Add with it filled in; adding (it's charged) stays your click.
  useEffect(() => { const d = new URLSearchParams(location.search).get("add"); if (d) { setAdd(d); setAdding(true); } }, []);
  const doAdd = async (d: string) => { const c = await charge("search.competitor_read", { settle: false, ref: d }); if (!c.ok) return; const e = act.addCompetitor(d); setErr(e); if (e) void refundCharge(c.id); else { void settleCharge(c.id); setAdd(""); setAdding(false); } };
  const vis = useVis(s);
  // Who outranks you in Google across the searches you track: competitors, but also review sites, media and forums.
  const serpRivals = useMemo(() => { const m = new Map<string, { beat: number; pos: number[] }>(); [...s.candidates, ...s.pages.filter((p) => p.state !== "stopped")].filter((c, i, a) => a.findIndex((x) => x.keyword === c.keyword) === i).forEach((c) => { const you = c.ranks?.you ?? 101; demoResearch(c.keyword, c.ranks, s.context?.site).serp.forEach((r) => { const d = r.url.split("/")[2]!; if (d === s.context?.site || r.pos >= you) return; const e = m.get(d) ?? { beat: 0, pos: [] }; e.beat++; e.pos.push(r.pos); m.set(d, e); }); }); return [...m.entries()].map(([d, e]) => ({ domain: d, beat: e.beat, avg: Math.round((e.pos.reduce((a, b) => a + b, 0) / e.pos.length) * 10) / 10 })).sort((a, b) => b.beat - a.beat).slice(0, 12); }, [s]);
  const TYPE = (d: string) => s.competitors.some((c) => c.domain === d) ? ["Competitor", "mute"] : /g2|capterra|getapp|softwareadvice/.test(d) ? ["Review site", "mute"] : /reddit|quora/.test(d) ? ["Forum", "mute"] : /forbes|investopedia|nolo|hubspot|zapier/.test(d) ? ["Media / guides", "mute"] : ["Other", "mute"];
  const site = s.context?.site ?? "fernway.io";
  const me = explore(s, site);
  const mineSet = new Set(me.rows.map((r) => r.keyword));
  const list = s.competitors.filter((c) => c.on).map((c) => explore(s, c.domain));
  return (
    <Shell>
      <PageHeader title="Competitors" sub={<span title="Traffic and links are estimates, like any SEO tool's">{list.length} tracked · Google, {s.context?.country}, this week</span>}
        actions={<><Link className="btn" href={`/competitors/compare`}>Compare</Link><button className="btn" onClick={() => setAdding(true)}><Icon name="plus" size={14} />Add competitor</button></>} />
      <ScheduleAsk keys={["search.competitor_refresh", "search.triggered"]} title="Keep competitor data up to date?" />
      {adding && <div className="compadd">
        <input className="input" autoFocus aria-label="Competitor's website" placeholder="competitor.com" value={add} onChange={(e) => { setAdd(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter" && add.trim()) doAdd(add); if (e.key === "Escape") setAdding(false); }} />
        <button className="btn" disabled={!add.trim()} onClick={() => doAdd(add)}>Add</button>
        <button className="btn ghost" onClick={() => { setAdding(false); setErr(""); }}>Cancel</button>
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      </div>}
      <div className="tabs" style={{ marginBottom: 20 }}>{([["google", "Google"], ["ai", "AI answers"]] as const).map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}</div>
        {tab === "ai" && <AiTable vis={vis} rivals={serpRivals.map((r) => r.domain)} you={s.context?.company ?? "You"} site={site} prompts={s.prompts.length} />}
        {tab === "google" && <>
          {s.removedCompetitor && Date.now() - (s.removedCompetitor.at ?? 0) < 10000 && <div className="cnote"><div className="errline" style={{ background: "var(--n100)", color: "var(--ink2)" }}><span className="grow">Removed {s.removedCompetitor.c.domain}</span><button className="btn small" onClick={() => act.undoRemoveCompetitor()}>Undo</button></div></div>}
          {list.length === 0 && !serpRivals.length && !s.competitors.length && <Section><Empty icon="users" title="No competitors yet" text={serpRivals.length ? `We found ${Math.min(4, serpRivals.length)} sites that outrank you` : "Add the sites you lose deals to"} action={<div className="row" style={{ justifyContent: "center" }}>{serpRivals.filter((r) => !/g2|capterra|reddit|quora|forbes|zapier|hubspot/.test(r.domain)).slice(0, 4).map((r) => <button key={r.domain} className="btn small" onClick={() => doAdd(r.domain)}><Favicon domain={r.domain} size={14} />{r.domain}</button>)}</div>} /></Section>}
          <GoogleTable aiTotal0={s.prompts.length * ENGINES.length} reading={Object.fromEntries(s.competitors.filter((c) => c.reading).map((c) => [c.domain, c.reading!.failed ? -1 : readingStep(c)]))} rows={[me, ...list].map((x) => ({ domain: x.domain, name: nameOf(x.domain), mine: x.mine, strength: x.strength, traffic: x.traffic, trend: x.history.map((h) => h.traffic), change: Math.round(((x.history.at(-1)!.traffic - x.history[0]!.traffic) / Math.max(1, x.history[0]!.traffic)) * 100), keywords: x.keywords, refDomains: x.refDomains, value: x.value, shared: x.mine ? 0 : x.rows.filter((r) => mineSet.has(r.keyword) && r.you != null).length, beats: x.mine ? 0 : x.rows.filter((r) => r.you != null && r.pos < r.you).length, ai: x.ai.length }))} aiTotal={s.prompts.length * ENGINES.length} />
          <RecentChanges />
          <Section title={list.length ? "Also outranking you" : "Sites outranking you · track the ones you compete with"}>
            <div className="tcard"><table className="dt ah"><thead><tr><th>Site</th><th>Type</th><th className="num" title="Tracked searches where it ranks above you">Beats you on</th><th className="num">Avg position</th><th /></tr></thead>
              <tbody>{(() => { const found = s.competitors.filter((c) => !c.on && !serpRivals.some((r) => r.domain === c.domain)).map((c) => ({ domain: c.domain, beat: 0, avg: 0 })); const others = [...found, ...serpRivals.filter((r) => !s.competitors.some((c) => c.on && c.domain === r.domain))]; return others.map((r) => { const [t, cls] = TYPE(r.domain); return <tr key={r.domain}><td><span className="site"><Favicon domain={r.domain} /><span className="lnk">{r.domain}</span></span></td><td><span className={`tag ${cls}`}>{t}</span></td><td className="num">{r.beat || "–"}</td><td className="num">{r.avg || "–"}</td><td className="num">{t === "Other" || t === "Competitor" ? <button className="btn small" onClick={() => doAdd(r.domain)}><Icon name="plus" size={12} />Track</button> : null}</td></tr>; }); })()}</tbody></table></div>
          </Section>
        </>}
    </Shell>
  );
}

type GRow = { domain: string; name: string; mine: boolean; strength: number; traffic: number; trend: number[]; change: number; keywords: number; refDomains: number; value: number; shared: number; beats: number; ai: number };
function GoogleTable({ rows, aiTotal, reading = {} }: { rows: GRow[]; aiTotal: number; aiTotal0?: number; reading?: Record<string, number> }) {
  const { sorted, Th } = useSort(rows, "traffic");
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="name">Site</Th><Th k="strength" num tip="0–100, from the number and strength of sites linking to it">Strength</Th><Th k="traffic" num tip="Estimated monthly visits from Google; line = last 12 months">Traffic</Th><Th k="keywords" num>Keywords</Th><Th k="refDomains" num>Ref. domains</Th><Th k="value" num tip="What the traffic would cost in ads">Value</Th><Th k="shared" num tip="Your tracked searches where you both rank">Shared</Th><Th k="beats" num tip="Tracked searches where they rank above you">Beats you</Th><Th k="ai" num tip={`Named in AI answers, of ${aiTotal}`}>AI answers</Th></tr></thead>
      <tbody>{sorted.map((r, i) => { const step = reading[r.domain]; if (step !== undefined) return <ReadingRow key={r.domain} r={r} i={i} step={step} />; return (
        <tr key={r.domain} className={`click ${r.mine ? "me" : ""} hoverx`} onClick={() => location.assign(`/competitors/${r.domain}`)}>
          <td className="rank">{i + 1}</td>
          <td><span className="site">{r.mine ? <YouMark /> : <Favicon domain={r.domain} size={18} />}<span><span className="lnk">{r.name}{r.mine && <span className="tag acc" style={{ marginLeft: 8 }}>You</span>}</span><span className="sub">{r.domain}</span></span></span></td>
          <td className="num"><Ring n={r.strength} /></td>
          <td className="num"><span className="tcell"><Spark data={r.trend} /><span style={{ minWidth: 48 }}>{fmt(r.traffic)}<br /><Delta n={r.change} pct /></span></span></td>
          <td className="num">{fmt(r.keywords)}</td>
          <td className="num">{fmt(r.refDomains)}</td>
          <td className="num">${fmt(r.value)}</td>
          <td className="num">{r.mine ? "–" : r.shared}</td>
          <td className="num">{r.mine ? "–" : r.beats}</td>
          <td className="num">{r.ai}{!r.mine && <button className="btn ghost small rmx" title="Stop tracking" onClick={(e) => { e.stopPropagation(); act.removeCompetitor(r.domain); }}><Icon name="x" size={12} /></button>}</td>
        </tr>); })}</tbody>
    </table></div>
  );
}

type ARow = { name: string; domain: string; visibility: number; mention: number; position: number; rival: boolean; mine: boolean };
function AiTable({ vis, rivals, you, site, prompts }: { vis: ReturnType<typeof aiVisibility>; rivals: string[]; you: string; site: string; prompts: number }) {
  const rows: ARow[] = [{ name: you, domain: site, visibility: vis.you.visibility, mention: vis.you.mention, position: vis.you.position ?? 99, rival: false, mine: true }, ...vis.brands.map((b) => ({ ...b, rival: rivals.includes(b.domain), mine: false }))];
  const { sorted, Th } = useSort(rows, "visibility");
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="name" tip={`Brands ChatGPT, Gemini and AI Overview name for your ${prompts} prompts`}>Brand</Th><Th k="visibility" num tip="0–100: how often it's named, weighted by how high in the answer">Visibility</Th><Th k="mention" num tip="Share of answers that name it">Mention rate</Th><Th k="position" num tip="Where it appears in the list of brands, on average">Avg position</Th><th>In Google</th></tr></thead>
      <tbody>{sorted.map((b, i) => <tr key={b.name} className={b.mine ? "me" : ""}>
        <td className="rank">{i + 1}</td>
        <td><span className="site">{b.mine ? <YouMark /> : <Favicon domain={b.domain} size={18} />}<span><span className="lnk">{b.name}{b.mine && <span className="tag acc" style={{ marginLeft: 8 }}>You</span>}</span><span className="sub">{b.domain}</span></span></span></td>
        <td className="num"><Bar v={b.visibility} max={100} /></td>
        <td className="num">{b.mention}%</td>
        <td className="num">{b.position === 99 ? "–" : b.position}</td>
        <td>{b.rival ? <span className="tag mute" title="Also outranks you in Google">Outranks you</span> : null}</td>
      </tr>)}</tbody>
    </table></div>
  );
}

/** A competitor still being read: its steps, and each cell filling in as its step lands. */
function ReadingRow({ r, i, step }: { r: GRow; i: number; step: number }) {
  const failed = step < 0;
  const at = (n: number, v: React.ReactNode) => (!failed && step >= n ? v : failed ? <span className="dim">–</span> : <Skel w={44} h={11} />);
  return (
    <tr className="adding">
      <td className="rank">{i + 1}</td>
      <td><span className="site"><Favicon domain={r.domain} size={18} /><span><span className="lnk">{r.name}</span>
        {failed ? <span className="small" style={{ color: "var(--er)" }}>Couldn't read {r.domain} <button className="linkbtn" onClick={() => act.retryCompetitor(r.domain)}>Try again</button> · <button className="linkbtn" onClick={() => act.removeCompetitor(r.domain)}>Remove</button></span>
          : <StepLine steps={READ_STEPS.map((l, k) => [l, k < step ? "done" : k === step ? "run" : "wait"] as [string, "done" | "run" | "wait"])} />}</span></span></td>
      <td className="num">{at(3, <Ring n={r.strength} />)}</td>
      <td className="num">{at(1, <span className="tcell"><Spark data={r.trend} /><span style={{ minWidth: 48 }}>{fmt(r.traffic)}</span></span>)}</td>
      <td className="num">{at(2, fmt(r.keywords))}</td>
      <td className="num">{at(3, fmt(r.refDomains))}</td>
      <td className="num">{at(1, `$${fmt(r.value)}`)}</td>
      <td className="num">{at(2, r.shared)}</td>
      <td className="num">{at(2, r.beats)}</td>
      <td className="num">{at(4, r.ai)}</td>
    </tr>
  );
}

/** What competitors changed on their sites lately: the search-relevant part of the workspace watch. */
function RecentChanges() {
  const { changes, now } = useWatch();
  const top = changes.filter(forSearch).slice(0, 3);
  if (!top.length) return null;
  return <Section title="Recent changes" action={<Link href="/competitors" className="small">All changes</Link>}><ChangeFeed changes={top} now={now} flat /></Section>;
}

/** Your own row's mark: your brand's first letter in the accent, since your site may have no favicon. */
function YouMark() { const c = useStore().context?.company ?? "You"; return <span className="youmark" aria-hidden="true">{c[0]}</span>; }
