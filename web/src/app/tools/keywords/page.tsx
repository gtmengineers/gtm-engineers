"use client";
// Tools › Keyword research: a seed keyword → clusters or every keyword on its own row, with SV, KD, traffic potential,
// CPC, intent, SERP features and a 12-month trend; sort on any column. "Write" puts a cluster in the Content Editor.
// Live reads /api/search/keywords (no 12-month trend, "Your KD" or benchmark there, so those columns are left out).
import { useRouter } from "next/navigation";
import { isLive } from "@/lib/mode";
import { useEffect, useMemo, useRef, useState } from "react";
import { fmt, INTENT, Shell } from "@/components/shell";
import { Empty, PageHeader, Section, SkelStrip, SkelTable, Working } from "@/components/ui";
import { MetricStrip, Spark, useSort } from "@/components/datatable";
import { KD } from "@/components/table";
import { cpc, features, hash, potential, trend } from "@/components/tools-data";
import { downloadCsv } from "@/lib/csv";
import { scoreOwnKeyword, yourKd } from "@/lib/search-kit";
import { act, helpers, useStore } from "@/lib/store";
import type { Candidate } from "@/lib/types";
import { CreditTag, withCredits } from "@/components/credits";
import { RecentRuns } from "@/components/audit-tools";
import { useToolRuns, whenRan } from "@/lib/tool-runs";
import type { LookupCluster } from "@/pipeline/search/keywords";
import { keywordStarters, STARTER_GROUPS, type KeywordStarter } from "@/lib/suggest";
import { demoSuggestInput } from "@/lib/demo-lazy";

type Cl = Candidate & { inPlan: boolean };
type KRow = { k: string; main: boolean; cluster: Cl; intent: string; vol: number; kd: number; yourKd: number; tp: number; cpc: number; trend: number[]; features: string[]; subs: number; bench: number };

export default function KeywordResearch() {
  return isLive() ? <LiveKeywordResearch /> : <DemoKeywordResearch />;
}

function DemoKeywordResearch() {
  const s = useStore(); const router = useRouter();
  const [seed, setSeed] = useState(""); useEffect(() => { const q = new URLSearchParams(location.search).get("q"); if (q) setSeed(q); }, []); const [run, setRun] = useState<string | null>(null);
  const [view, setView] = useState<"clusters" | "queries">("clusters");
  const [intent, setIntent] = useState("All"); const [maxKd, setMaxKd] = useState(100);
  // Each search is a run kept in the workspace, so leaving the page doesn't lose it.
  const tr = useToolRuns("keywords", false);
  const loading = tr.runFor(run)?.status === "running";
  const picked = useRef(false);
  useEffect(() => { if (picked.current || !tr.runs.length) return; picked.current = true; const going = tr.pickUp(); if (going) { setRun(going); setSeed(going); } }, [tr.runs]);
  const history = useMemo(() => [...new Set([...(run ? [run] : []), ...s.topics.map((t) => t.name.toLowerCase().replace(/ \(core\)/, ""))])].slice(0, 6), [run, s.topics]);
  const clusters: Cl[] = useMemo(() => {
    if (!run) return [];
    const words = run.toLowerCase().split(/\s+/).filter((w) => w.length > 2);
    const all = [...s.candidates, ...s.pages.filter((p) => p.state !== "stopped")];
    const hit = all.filter((c) => words.some((w) => c.keyword.includes(w.replace(/s$/, ""))));
    const extra = [run, `${run} software`, `best ${run} tools`, `how to ${run}`, `${run} template`].filter((k) => !hit.some((c) => c.keyword === k)).map((k) => scoreOwnKeyword(k));
    return [...hit, ...extra].filter((c, i, a) => a.findIndex((x) => x.keyword === c.keyword) === i).map((c) => ({ ...c, inPlan: s.pages.some((p) => p.keyword === c.keyword && p.state !== "stopped") }));
  }, [run, s.candidates, s.pages]);
  const shown = clusters.filter((c) => (intent === "All" || INTENT(c) === intent) && c.kd <= maxKd);
  const pagesOn = (c: Candidate) => s.pages.filter((p) => p.topic === c.topic && p.state === "published").length + (c.ranks?.you ? 1 : 0);
  const row = (k: string, vol: number, kd: number, c: Cl, main: boolean): KRow => {
    const it = INTENT({ ...c, keyword: k });
    return { k, main, cluster: c, intent: it, vol, kd, yourKd: yourKd(kd, pagesOn(c), c.ranks?.you), tp: main && c.tp ? c.tp : potential(k, vol), cpc: cpc(k, it === "Commercial"), trend: trend(k, vol), features: features(k, main && c.aiOverview), subs: c.related.length, bench: 62 + (hash(c.keyword) % 15) };
  };
  const clusterRows = shown.map((c) => row(c.keyword, c.volume, c.kd, c, true));
  // Queries: every keyword on its own row (main keywords and their sub-keywords), with the cluster it belongs to.
  const queryRows = shown.flatMap((c) => [row(c.keyword, c.volume, c.kd, c, true), ...c.related.map((k) => row(k, 20 + (hash(k) % Math.max(40, Math.round(c.volume / 2))), Math.max(1, c.kd - 4 + (hash(k) % 9)), c, false))]).filter((q, i, a) => a.findIndex((x) => x.k === q.k) === i);
  const rows = view === "queries" ? queryRows : clusterRows;
  const write = (c: Cl) => {
    const existing = s.pages.find((p) => p.keyword === c.keyword && p.state !== "stopped"); if (existing) { router.push(`/content/${existing.id}`); return; }
    if (!s.candidates.some((x) => x.id === c.id)) act.addOwnKeyword(c.keyword);
    const id = helpers.state().candidates.find((x) => x.keyword === c.keyword)?.id;
    const ids = id ? act.planKeywords([id]) : []; if (ids[0]) router.push(`/content/${ids[0]}`);
  };
  // A topic searched before opens its saved results without paying again.
  const go = (k: string) => { if (tr.runFor(k)) { setSeed(k); setRun(k); return; } void withCredits("search.keyword_research", () => { setSeed(k); setRun(k); void tr.start(k, {}); }, { ref: k }); };
  const sv = rows.reduce((n, r) => n + r.vol, 0);
  return (
    <Shell>
      <PageHeader title="Keyword research" sub={[s.context?.country, s.context?.language].filter(Boolean).join(" · ") || undefined} />
      <div className="col" style={{ gap: 12 }}>
        <div className="addrow" style={{ maxWidth: 640 }}><input aria-label="Topic" className="input" placeholder="Topic" value={seed} onChange={(e) => setSeed(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && seed.trim()) go(seed.trim().toLowerCase()); }} /><button className="btn primary" disabled={!seed.trim()} onClick={() => go(seed.trim().toLowerCase())}>Find keywords</button></div>
        {run && history.length > 1 && <div className="row" style={{ gap: 8 }}><span className="small dim">Recent</span>{history.map((h) => <button key={h} className={`chip kwchip ${h === run ? "on" : ""}`} onClick={() => go(h)}>{h}</button>)}</div>}
      </div>
      {!run ? <>{tr.runs.length > 0 && <RecentRuns title="Recent searches" what="Topic" runs={tr.runs} label={(x) => x.ref} onOpen={(x) => go(x.ref)} />}<Starters go={go} /></>
        : loading ? <Section><Working>Finding keywords for “{run}” · a few seconds · you can leave this page</Working><div className="col" style={{ gap: 16 }}><SkelStrip n={4} /><SkelTable rows={6} cols={8} /></div></Section>
        : <>
          <Section><MetricStrip items={[
            { label: view === "queries" ? "Keywords" : "Clusters", value: fmt(rows.length), sub: view === "queries" ? `in ${shown.length} clusters` : `${fmt(queryRows.length)} keywords` },
            { label: "Total SV", value: fmt(sv), sub: "searches a month" },
            { label: "Avg KD", value: rows.length ? Math.round(rows.reduce((n, r) => n + r.kd, 0) / rows.length) : "–", sub: `${rows.filter((r) => r.kd < 30).length} easy` },
            { label: "Traffic potential", value: fmt(rows.reduce((n, r) => n + r.tp, 0)), sub: `${clusters.filter((c) => c.inPlan).length} in your plan` },
          ]} /></Section>
          <Section title={<>Results for “{run}”</>}>
            <div className="tcard">
              <div className="tbar">
                <select className="input" aria-label="Intent" style={{ width: 160 }} value={intent} onChange={(e) => setIntent(e.target.value)}>{["All", "Informational", "Commercial", "Navigational"].map((i) => <option key={i} value={i}>{i === "All" ? "Any intent" : i}</option>)}</select>
                <select className="input" aria-label="Keyword difficulty" style={{ width: 150 }} value={maxKd} onChange={(e) => setMaxKd(Number(e.target.value))}><option value={100}>Any KD</option><option value={30}>KD under 30</option><option value={50}>KD under 50</option></select>
                <span className="grow" />
                <div className="chips" role="group" aria-label="View"><button className={view === "clusters" ? "on" : ""} onClick={() => setView("clusters")}>Clusters {shown.length}</button><button className={view === "queries" ? "on" : ""} onClick={() => setView("queries")}>Keywords {queryRows.length}</button></div>
                <button className="btn ghost small" onClick={() => downloadCsv(`keyword-research-${run.replace(/\s+/g, "-")}`, ["Main keyword", "Intent", "Sub-keywords", "Searches/mo", "KD", "Content Score benchmark"], shown.map((c) => [c.keyword, INTENT(c), c.related.join("; "), c.volume, c.kd, 62 + (hash(c.keyword) % 15)]))}>Export CSV</button>
              </div>
              {rows.length ? <KwTable key={view} rows={rows} clusters={view === "clusters"} write={write} />
                : <div className="tempty"><Empty icon="filter" title="No keywords match" action={<button className="btn small" onClick={() => { setIntent("All"); setMaxKd(100); }}>Clear filters</button>} /></div>}
            </div>
          </Section>
        </>}
    </Shell>
  );
}

/** Starter chips before anything is typed: from what you sell, your own searches just off page one, what competitors
 * rank for, and your buyers' problems. Nothing is bought until a chip is clicked (then it runs the normal research).
 * Demo builds them here; live reads /api/search/suggest?for=keywords.
 */
function Starters({ go, fallback = [] }: { go: (k: string) => void; fallback?: string[] }) {
  const s = useStore();
  const [live, setLive] = useState<KeywordStarter[] | null>(null);
  useEffect(() => {
    if (!isLive()) return; let on = true;
    fetch("/api/search/suggest?for=keywords", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { starters: [] })).then((j) => on && setLive(j.starters ?? [])).catch(() => on && setLive([]));
    return () => { on = false; };
  }, []);
  const demo = useMemo(() => (isLive() ? null : keywordStarters(demoSuggestInput(s))), [s]);
  const list = live ?? demo;
  const loading = isLive() && live === null;
  const groups = STARTER_GROUPS.map(([g, label]) => [label, (list ?? []).filter((x) => x.group === g)] as const).filter(([, xs]) => xs.length);
  const extra = fallback.filter((f) => !(list ?? []).some((x) => x.keyword === f));
  return (
    <Section>
      <div className="card col" style={{ gap: 14 }}>
        <div><h2 className="cardh" style={{ margin: 0 }}>Start with a topic</h2><span className="small dim">Pick one or type your own</span></div>
        {loading ? <div className="row" style={{ gap: 8 }}>{[0, 1, 2, 3].map((i) => <span key={i} className="sp-skel" style={{ width: 140, height: 28, borderRadius: 14 }} />)}</div>
          : groups.length || extra.length ? <>
            {groups.map(([label, xs]) => (
              <div key={label} className="row" style={{ gap: 8, alignItems: "center" }}>
                <span className="small dim" style={{ width: 170, flexShrink: 0 }}>{label}</span>
                {xs.map((x) => <button key={x.keyword} className="chip kwchip" title={x.why} onClick={() => go(x.keyword)}>{x.keyword}</button>)}
              </div>))}
            {extra.length > 0 && <div className="row" style={{ gap: 8, alignItems: "center" }}><span className="small dim" style={{ width: 170, flexShrink: 0 }}>Your plan</span>{extra.map((h) => <button key={h} className="chip kwchip" onClick={() => go(h)}>{h}</button>)}</div>}
          </> : <span className="small dim">Type a topic above</span>}
      </div>
    </Section>
  );
}

type LiveCluster = LookupCluster & { candidate: Candidate };

function LiveKeywordResearch() {
  const s = useStore(); const router = useRouter();
  const [seed, setSeed] = useState(""); useEffect(() => { const q = new URLSearchParams(location.search).get("q"); if (q) setSeed(q); }, []); const [run, setRun] = useState<string | null>(null);
  const [err, setErr] = useState("");
  const [view, setView] = useState<"clusters" | "queries">("clusters");
  const [intent, setIntent] = useState("All"); const [maxKd, setMaxKd] = useState(100);
  // Each search is a background job saved for the company; leaving the page and coming back picks it up, and a topic
  // searched before opens its saved results without paying again.
  const tr = useToolRuns("keywords", true);
  const cur = tr.runFor(run);
  const loading = cur?.status === "running";
  const results: Record<string, LiveCluster[]> = run ? { [run]: ((tr.resultFor(run) as { clusters?: LiveCluster[] } | undefined)?.clusters) ?? [] } : {};
  const has = !!(run && tr.resultFor(run));
  const picked = useRef(false);
  useEffect(() => { if (picked.current || !tr.loaded || !tr.runs.length) return; picked.current = true; const going = tr.pickUp(); if (going && !run) { setRun(going); setSeed(going); } }, [tr.loaded, tr.runs, run]);
  const { open } = tr;
  useEffect(() => { if (run) void open(run); }, [run, cur?.doneId, open]);
  const failed = err || (cur?.status === "failed" ? cur.error ?? "That didn't work this time. Try again in a few minutes." : "");
  const history = tr.runs.map((x) => x.ref).slice(0, 6);
  const examples = s.topics.map((t) => t.name.toLowerCase().replace(/ \(core\)/, "")).filter((t) => !history.includes(t)).slice(0, 3);
  const inPlan = (k: string) => s.pages.some((p) => p.keyword === k && p.state !== "stopped");
  const clusters: Cl[] = (run ? results[run] ?? [] : []).map((c) => ({ ...c.candidate, inPlan: inPlan(c.keyword) }));
  const byId = new Map((run ? results[run] ?? [] : []).map((c) => [c.id, c]));
  const shown = clusters.filter((c) => (intent === "All" || byId.get(c.id)?.intent === intent) && c.kd <= maxKd);
  const row = (k: { keyword: string; volume: number; kd: number; cpc: number; intent: string; features: string[] }, c: Cl, main: boolean, tp: number): KRow =>
    ({ k: k.keyword, main, cluster: c, intent: k.intent, vol: k.volume, kd: k.kd, yourKd: 0, tp, cpc: k.cpc, trend: [], features: k.features, subs: main ? c.related.length : 0, bench: 0 });
  const clusterRows = shown.map((c) => row(byId.get(c.id)!, c, true, c.tp));
  const queryRows = shown.flatMap((c) => { const l = byId.get(c.id)!; return [row(l, c, true, c.tp), ...l.related.map((r) => row(r, c, false, r.volume))]; }).filter((q, i, a) => a.findIndex((x) => x.k === q.k) === i);
  const rows = view === "queries" ? queryRows : clusterRows;
  const write = (c: Cl) => {
    const existing = s.pages.find((p) => p.keyword === c.keyword && p.state !== "stopped"); if (existing) { router.push(`/content/${existing.id}`); return; }
    if (!s.candidates.some((x) => x.keyword === c.keyword)) act.addCandidate(c);
    const id = helpers.state().candidates.find((x) => x.keyword === c.keyword)?.id;
    const ids = id ? act.planKeywords([id]) : []; if (ids[0]) router.push(`/content/${ids[0]}`);
  };
  const go = async (k: string, again = false) => {
    setSeed(k); setErr(""); setRun(k);
    const had = tr.runFor(k);
    if (!again && had && (had.status === "running" || had.doneId)) return;
    const e = await tr.start(k, { seed: k, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" } });
    if (e) setErr(e);
  };
  const sv = rows.reduce((n, r) => n + r.vol, 0);
  return (
    <Shell>
      <PageHeader title="Keyword research" sub={[s.context?.country, s.context?.language].filter(Boolean).join(" · ") || undefined} />
      <div className="col" style={{ gap: 12 }}>
        <div className="addrow" style={{ maxWidth: 640 }}><input aria-label="Topic" className="input" placeholder="Topic" value={seed} onChange={(e) => setSeed(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && seed.trim()) void go(seed.trim().toLowerCase()); }} /><button className="btn primary" disabled={!seed.trim() || tr.runFor(seed.trim().toLowerCase())?.status === "running"} onClick={() => void go(seed.trim().toLowerCase())}>Find keywords</button><CreditTag action="search.keyword_research" /></div>
        {run && history.length > 1 && <div className="row" style={{ gap: 8 }}><span className="small dim">Recent</span>{history.map((h) => <button key={h} className={`chip kwchip ${h === run ? "on" : ""}`} onClick={() => void go(h)}>{h}</button>)}</div>}
      </div>
      {!run ? <>{tr.runs.length > 0 && <RecentRuns title="Recent searches" what="Topic" runs={tr.runs} label={(x) => x.ref} onOpen={(x) => void go(x.ref)} />}<Starters go={(k) => void go(k)} fallback={examples} /></>
        : loading || (!has && !failed) ? <Section>{loading && <Working>Finding keywords for “{run}” · about 15 seconds · you can leave this page</Working>}<div className="col" style={{ gap: 16 }}><SkelStrip n={4} /><SkelTable rows={6} cols={7} /></div></Section>
        : failed && !has ? <Section><Empty icon="search" title="Couldn't find keywords" text={failed} action={<button className="btn small" onClick={() => void go(run, true)}>Try again</button>} /></Section>
        : <>
          <Section><MetricStrip items={[
            { label: view === "queries" ? "Keywords" : "Clusters", value: fmt(rows.length), sub: view === "queries" ? `in ${shown.length} clusters` : `${fmt(queryRows.length)} keywords` },
            { label: "Total SV", value: fmt(sv), sub: "searches a month" },
            { label: "Avg KD", value: rows.length ? Math.round(rows.reduce((n, r) => n + r.kd, 0) / rows.length) : "–", sub: `${rows.filter((r) => r.kd < 30).length} easy` },
            { label: "Traffic potential", value: fmt(rows.reduce((n, r) => n + r.tp, 0)), sub: `${clusters.filter((c) => c.inPlan).length} in your plan` },
          ]} /></Section>
          <Section title={<>Results for “{run}”</>} action={<span className="row small" style={{ gap: 12 }}><span className="dim">searched {whenRan(cur?.doneAt)}</span><button className="btn small" onClick={() => void go(run, true)}>Search again</button></span>}>
            <div className="tcard">
              <div className="tbar">
                <select className="input" aria-label="Intent" style={{ width: 160 }} value={intent} onChange={(e) => setIntent(e.target.value)}>{["All", "Informational", "Commercial", "Navigational"].map((i) => <option key={i} value={i}>{i === "All" ? "Any intent" : i}</option>)}</select>
                <select className="input" aria-label="Keyword difficulty" style={{ width: 150 }} value={maxKd} onChange={(e) => setMaxKd(Number(e.target.value))}><option value={100}>Any KD</option><option value={30}>KD under 30</option><option value={50}>KD under 50</option></select>
                <span className="grow" />
                <div className="chips" role="group" aria-label="View"><button className={view === "clusters" ? "on" : ""} onClick={() => setView("clusters")}>Clusters {shown.length}</button><button className={view === "queries" ? "on" : ""} onClick={() => setView("queries")}>Keywords {queryRows.length}</button></div>
                <button className="btn ghost small" onClick={() => downloadCsv(`keyword-research-${run.replace(/\s+/g, "-")}`, ["Main keyword", "Intent", "Sub-keywords", "Searches/mo", "KD", "CPC"], shown.map((c) => { const l = byId.get(c.id)!; return [c.keyword, l.intent, c.related.join("; "), l.volume, l.kd, l.cpc]; }))}>Export CSV</button>
              </div>
              {rows.length ? <KwTable key={view} rows={rows} clusters={view === "clusters"} write={write} live />
                : <div className="tempty"><Empty icon="filter" title="No keywords match" action={clusters.length ? <button className="btn small" onClick={() => { setIntent("All"); setMaxKd(100); }}>Clear filters</button> : undefined} /></div>}
            </div>
          </Section>
        </>}
    </Shell>
  );
}

// Fewer columns by default (TP, CPC and Your KD behind "More columns"), and no job-hunting or other-country searches
// unless asked (customers are US B2B).
const OFF_MARKET = /\b(jobs?|salary|salaries|careers?|hiring|internship|resume|uk|india|australia|canada|london|nz|ireland)\b/i;
function KwTable({ rows: all, clusters, write, live }: { rows: KRow[]; clusters: boolean; write: (c: Cl) => void; live?: boolean }) {
  const [more, setMore] = useState(false); const [every, setEvery] = useState(false);
  const hidden = all.filter((r) => OFF_MARKET.test(r.k)).length;
  const rows = every ? all : all.filter((r) => !OFF_MARKET.test(r.k));
  const { sorted, Th } = useSort(rows, "vol");
  return (
    <>
    <div className="row small" style={{ gap: 16, justifyContent: "flex-end", marginBottom: 8 }}>
      {hidden > 0 && <button className="linkbtn small" onClick={() => setEvery(!every)} title="Job searches and other countries' searches">{every ? "Hide job and other-country searches" : `Show ${hidden} job and other-country searches`}</button>}
      <button className="linkbtn small" aria-expanded={more} onClick={() => setMore(!more)}>{more ? "Fewer columns" : "More columns"}</button>
    </div>
    <div className="tscroll"><table className="dt ah kwt">
      <thead><tr>
        <Th k="k">{clusters ? "Main keyword" : "Keyword"}</Th><Th k="intent" tip="I informational · C commercial · N navigational">Intent</Th>
        <Th k="vol" num tip="Searches a month">SV</Th>{!live && <th className="num" title="Searches a month, last 12 months">Trend</th>}
        <Th k="kd" num tip="Keyword difficulty, 0–100">KD</Th>
        {more && !live && <Th k="yourKd" num tip="How hard it is for your site, from your site's strength and the pages you already have on the topic">Your KD</Th>}
        {more && <Th k="tp" num tip="Visits the top page gets from every search it ranks for">TP</Th>}
        {more && <Th k="cpc" num tip="Cost per click in ads">CPC</Th>}
        <th>SERP features</th>
        {clusters && !live && <Th k="bench" num tip="Average Content Score of the pages ranking for it: what yours should beat">To beat</Th>}
        <th />
      </tr></thead>
      <tbody>{sorted.map((r) => (
        <tr key={r.k}>
          <td><span className="lnk">{r.k}</span>{clusters ? r.subs > 0 && <span className="sub" title={r.cluster.related.join(", ")}>{r.subs} sub-keywords</span> : !r.main && <span className="sub">in {r.cluster.keyword}</span>}</td>
          <td><span className="itag" title={r.intent}>{r.intent[0]}</span></td>
          <td className="num">{fmt(r.vol)}</td>
          {!live && <td className="num"><Spark data={r.trend} w={56} h={18} /></td>}
          <td className="num"><KD kd={r.kd} /></td>
          {more && !live && <td className="num"><KD kd={r.yourKd} /></td>}
          {more && <td className="num">{fmt(r.tp)}</td>}
          {more && <td className="num">${r.cpc.toFixed(2)}</td>}
          <td><span className="serpf" title={r.features.join(", ")}>{r.features.length ? <>{r.features.slice(0, 2).map((f) => <span key={f}>{f}</span>)}{r.features.length > 2 && <span>+{r.features.length - 2}</span>}</> : <i className="dim">–</i>}</span></td>
          {clusters && !live && <td className="num">{r.bench}</td>}
          <td className="num"><button className="btn small" onClick={() => write(r.cluster)}>{r.cluster.inPlan ? "Open" : "Write"}</button></td>
        </tr>))}</tbody>
    </table></div>
    </>
  );
}
