"use client";
// Topical Map: your topic clusters (covered, partly, not covered) with keyword difficulty and searches; open one for
// its related terms (LSI) and article ideas, each with Write. A competitor filter shows where one competitor ranks;
// Export gives the cannibalisation report.
import { useRouter } from "next/navigation";
import { LiveEmpty } from "@/components/live-empty";
import { isLive } from "@/lib/mode";
import { Fragment, useState } from "react";
import { fmt, Shell, Tip } from "@/components/shell";
import { NewContent } from "@/components/new-content";
import { KD } from "@/components/table";
import { nameOf } from "@/lib/competitors";
import { downloadCsv } from "@/lib/csv";
import { demoResearch, demoSitePages, TOPIC_OF } from "@/lib/demo-lazy";
import { yourKd } from "@/lib/search-kit";
import { act, useStore } from "@/lib/store";
import { Empty, PageHeader, SkelTable, Working } from "@/components/ui";
import { Favicon, useSort } from "@/components/datatable";
import { PlanFixButtons, planFailLine } from "@/components/plan-status";
import { Icon } from "@/components/icons";

// Live: terms only from pages that have been researched for real; the demo derives them per keyword.
const terms = (arts: { keyword: string; ranks?: Record<string, number | null>; research?: { terms: { term: string; min: number; max: number }[] } }[]) => { const m = new Map<string, { term: string; min: number; max: number }>(); arts.slice(0, 3).forEach((a) => (isLive() ? a.research?.terms ?? [] : demoResearch(a.keyword, a.ranks).terms).slice(1).forEach((t) => { if (!m.has(t.term)) m.set(t.term, t); })); return [...m.values()].slice(0, 12); };
// Live: no page sits under a demo topic (live topic ids are never the demo's "t-…" names).
const topicOfPage = (k: string) => (isLive() || /pricing|security/.test(k) ? "" : /nda/.test(k) ? "t-templates" : TOPIC_OF(k));

export default function TopicalMap() {
  const s = useStore(); const router = useRouter();
  const [open, setOpen] = useState<string | null>(null);
  const [comp, setComp] = useState<string>("");
  const [gaps, setGaps] = useState(false);
  const [wizard, setWizard] = useState<string | null>(null);
  const site = isLive() ? s.audit?.pages ?? [] : demoSitePages();
  const plan = s.pages.filter((p) => p.state !== "stopped" && p.state !== "proposed");
  const ideas = [...s.candidates.filter((c) => c.section !== "notfor"), ...plan];
  const clusters = s.topics.filter((t) => t.on).map((t) => {
    const arts = ideas.filter((c) => c.topic === t.id).filter((c, i, a) => a.findIndex((x) => x.keyword === c.keyword) === i);
    const pages = site.filter((p) => topicOfPage(p.keyword) === t.id);
    const covered = arts.filter((a) => (a.ranks?.you ?? 99) <= 10 || plan.some((p) => p.keyword === a.keyword && p.state === "published")).length;
    const state = arts.length && covered / arts.length >= 0.5 ? "covered" : covered || pages.length ? "partly" : "not";
    const kd = arts.length ? Math.round(arts.reduce((n, a) => n + a.kd, 0) / arts.length) : 0;
    // The competitor in the top 10 most often across the cluster.
    const tops = new Map<string, number>(); arts.forEach((a) => Object.entries(a.ranks ?? {}).forEach(([d, r]) => { if (d !== "you" && r != null && r <= 10) tops.set(d, (tops.get(d) ?? 0) + 1); }));
    const [top, topN] = [...tops.entries()].sort((x, y) => y[1] - x[1])[0] ?? ["", 0];
    return { id: t.id, name: t.name, t, arts, pages, covered, state, pct: arts.length ? covered / arts.length : 0, n: arts.length, sv: arts.reduce((n, a) => n + a.volume, 0), kd, ykd: yourKd(kd, pages.length), top, topN, vs: comp ? arts.filter((a) => (a.ranks?.[comp] ?? 99) <= 10).length : 0 };
  });
  const { sorted, Th } = useSort(clusters, "sv");
  const STATE: Record<string, [string, string]> = { covered: ["Covered", "good"], partly: ["Partly covered", "warn"], not: ["Not covered", "mute"] };
  // Nothing built yet: one button that starts the keyword plan, the same action Search uses.
  // A failed plan (empty wallet, AI signed out) says why, with the button that fixes it, the same as Overview.
  if (isLive() && !s.topics.length) return <Shell><LiveEmpty title="Topical map" icon="hex" heading={s.discovery === "running" ? "Building your map" : s.planError ? "Your topic map didn't build" : "No topics yet"} text={s.discovery !== "running" && s.planError ? planFailLine(s.planError) : "Your buyers' searches, grouped by topic, and which ones your site already answers"}
    extra={s.discovery === "running" ? <Working>Grouping your buyers' searches into topics · a few minutes</Working> : s.planError ? <span className="row" style={{ gap: 8, justifyContent: "center" }}><PlanFixButtons /></span> : <button className="btn primary" onClick={() => act.findKeywordIdeas()}>Build my topic map</button>} /></Shell>;
  const status = (k: string, you?: number | null) => { const p = plan.find((x) => x.keyword === k); return p ? (p.state === "published" ? ["Published", "good"] : ["In your plan", "acc"]) : (you ?? 99) <= 10 ? ["Covered", "good"] : ["Not covered", "mute"]; };
  // Write: in the plan already → open it; otherwise the New content wizard, filled in, ending with "Claude writes it"
  // or "Write it yourself".
  const write = (c: (typeof ideas)[number]) => { const p = plan.find((x) => x.keyword === c.keyword); if (p) { router.push(`/content/${p.id}`); return; } setWizard(c.keyword); };
  // Two or more of your pages on the same main keyword. Live: from your own pages, never the demo rows.
  const twins = isLive() ? site.filter((p, _, a) => p.keyword && a.filter((x) => x.keyword === p.keyword).length > 1).sort((a, b) => a.keyword.localeCompare(b.keyword)) : null;
  const cannibal = () => downloadCsv("cannibalization-report", ["Keyword", "URL", "Position", "Impressions"], twins ? twins.map((p) => [p.keyword, p.url, p.position ?? "", p.impressions]) : [["contract management software for small business", "/", 14, 4100], ["contract management software for small business", "/blog/saas-contracts", 41, 380]]);
  if (s.discovery !== "done") return <Shell><PageHeader title="Topical map" sub="Building your map" /><div className="col sx-load"><Working>Grouping your keywords into topics · a few minutes</Working><SkelTable rows={6} cols={7} /></div></Shell>;
  const shown = sorted.filter((c) => !gaps || c.state !== "covered");
  // The best keyword (most searches) of each topic nobody covers yet, for "Plan uncovered topics".
  const uncovered = clusters.filter((c) => c.state === "not").map((c) => [...c.arts].sort((a, b) => b.volume - a.volume)[0]).filter((a): a is NonNullable<typeof a> => !!a && s.candidates.some((x) => x.id === a.id) && !plan.some((p) => p.keyword === a.keyword)).map((a) => a.id);
  return (
    <Shell>
      <PageHeader title="Topical map" sub={`${clusters.length} topics · you answer ${clusters.filter((c) => c.state === "covered").length}`}
        actions={<>{(!twins || twins.length > 0) && <button className="btn ghost small" title="A CSV of keywords where two of your pages compete with each other" onClick={cannibal}>Pages competing with each other</button>}{uncovered.length > 0 && <button className="btn" title="Adds the top keyword of each uncovered topic to your plan" onClick={() => act.planKeywords(uncovered)}>Plan {uncovered.length} uncovered topic{uncovered.length === 1 ? "" : "s"}</button>}</>} />
      <div className="rbar">
        <div className="chips"><button className={!gaps ? "on" : ""} onClick={() => setGaps(false)}>All</button><button className={gaps ? "on" : ""} onClick={() => setGaps(true)}>Not covered</button></div>
        <select aria-label="Competitor" className="input" style={{ width: 220 }} value={comp} onChange={(e) => setComp(e.target.value)}><option value="">Compare with…</option>{s.competitors.filter((c) => c.on).map((c) => <option key={c.domain} value={c.domain}>{nameOf(c.domain)}</option>)}</select>
      </div>
        {shown.length === 0 ? <Empty icon="check2" title="Every topic covered" action={<button className="btn" onClick={() => setGaps(false)}>Show all topics</button>} /> : <div className="tcard"><table className="dt ah sx-map">
          <thead><tr><th style={{ width: 28 }} /><Th k="name">Topic</Th><Th k="pct" tip="How many searches in this topic your site already ranks for (top 10) or has a page on. Green: half or more. Blue: some.">Coverage</Th><Th k="n" num>Keywords</Th><Th k="sv" num tip="Searches a month across the cluster">SV</Th><Th k="ykd" num tip="How hard it is for your site (0–100), from your site's strength and the pages you already have on the topic. Hover a number for the usual KD.">KD</Th><Th k="topN" num tip="The competitor in the top 10 most often">Top competitor</Th><th>Your pages</th>{comp && <Th k="vs" num>{nameOf(comp)} top 10</Th>}<th style={{ width: 70 }} /></tr></thead>
          <tbody>{shown.map((c) => (
            <Fragment key={c.t.id}>
              <tr className="click" onClick={() => setOpen(open === c.t.id ? null : c.t.id)}>
                <td className="dim"><span style={{ display: "inline-flex", transform: open === c.t.id ? "rotate(90deg)" : undefined }}><Icon name="chevron" size={14} /></span></td>
                <td><div className="rowtitle">{c.t.name}</div><div className="tiny dim">{c.t.offering}</div></td>
                <td><span className="sx-cov" title={STATE[c.state]![0]}><i><b className={c.state} style={{ width: `${Math.max(c.pct ? 4 : 0, Math.round(c.pct * 100))}%` }} /></i><span>{c.covered}/{c.n}</span></span></td>
                <td className="num">{c.n}</td><td className="num">{fmt(c.sv)}</td><td className="num" title={`For any site: KD ${c.kd}`}><KD kd={c.ykd} /></td>
                <td className="num">{c.top ? <span className="sx-who" title={`${nameOf(c.top)} is in the top 10 for ${c.topN} of ${c.n}`}><Favicon domain={c.top} /><span>{c.topN}/{c.n}</span></span> : <span className="dim">–</span>}</td>
                <td className="small dim" title={c.pages.map((p) => (p.url === "/" ? "Home page" : p.url)).join("\n")}>{c.pages.length ? `${c.pages.length} page${c.pages.length === 1 ? "" : "s"}` : "–"}</td>
                {comp && <td className="num">{c.vs}</td>}<td />
              </tr>
              {open === c.t.id && <tr style={{ background: "var(--n25)" }}><td /><td colSpan={comp ? 9 : 8} className="wrap"><div className="tiny dim" style={{ marginBottom: 4 }}><Tip text="Words and phrases the top pages for this topic use (often called LSI keywords). The brief and the editor's term list use the same ones.">Related terms (LSI)</Tip></div><div className="termwrap">{terms(c.arts).map((t) => <span key={t.term} className="term">{t.term} <span>{t.min}–{t.max}×</span></span>)}</div></td></tr>}
              {open === c.t.id && c.arts.filter((a) => !gaps || status(a.keyword, a.ranks?.you)[0] === "Not covered").map((a) => { const [st, cls] = status(a.keyword, a.ranks?.you); const best = Object.entries(a.ranks ?? {}).filter(([d, r]) => d !== "you" && r != null).sort((x, y) => x[1]! - y[1]!)[0]; return (
                <tr key={a.keyword} style={{ background: "var(--n25)" }}>
                  <td /><td style={{ paddingLeft: 24 }}><span className="kwlink">{a.keyword}</span></td>
                  <td><span className={`tag ${cls}`}>{st}</span></td>
                  <td className="num">{a.ranks?.you ? `#${a.ranks.you}` : "—"}</td><td className="num">{fmt(a.volume)}</td><td className="num" title={`For any site: KD ${a.kd}`}><KD kd={yourKd(a.kd, c.pages.length, a.ranks?.you)} /></td>
                  <td className="num">{best ? <span className="sx-who" title={`${nameOf(best[0])} ranks #${best[1]}`}><Favicon domain={best[0]} /><span>#{best[1]}</span></span> : <span className="dim">–</span>}</td>
                  <td />
                  {comp && <td className="num">{a.ranks?.[comp] ? `#${a.ranks[comp]}` : "—"}</td>}
                  <td><button className="btn small" onClick={() => write(a)}>{st === "In your plan" || st === "Published" ? "Open" : "Write"}</button></td>
                </tr>); })}
            </Fragment>
          ))}</tbody>
        </table></div>}
      {wizard && <NewContent initial={wizard} onClose={() => setWizard(null)} />}
    </Shell>
  );
}
