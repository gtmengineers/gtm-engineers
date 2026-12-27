"use client";
// The page audit (Content audit › Checked pages) and Tools › SERP Analyzer (one search, factor by factor). Both run as
// background jobs saved for the company (lib/tool-runs.ts), so leaving the page loses nothing.
import { useRouter } from "next/navigation";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { fmt, Ring, Tip } from "@/components/shell";
import { Favicon, Ring as Strength, useSort } from "@/components/datatable";
import { Score } from "@/components/table";
import { ctr, hash } from "@/components/tools-data";
import { Empty, Section, Skel, SkelChart, SkelTable, Working } from "@/components/ui";
import { demoResearch, questionVolume } from "@/lib/demo-lazy";
import { act, auditVerb, plannedFor, useStore } from "@/lib/store";
import type { PageCheck } from "@/lib/types";
import type { SerpFactorRow, SerpOverview } from "@/pipeline/search/serp";
import { CreditTag, withCredits } from "@/components/credits";
import { isLive } from "@/lib/mode";
import { useToolRuns, whenRan, type ToolRun } from "@/lib/tool-runs";


/** One verdict wording everywhere on the page audit: OK, Add or Cut; the number says how much. */
function Verdict({ v }: { v: "ok" | "add" | "cut" | "fix" }) { return <span className={`tag ${v === "ok" ? "good" : "warn"}`}>{{ ok: "OK", add: "Add", cut: "Cut", fix: "Fix" }[v]}</span>; }

export function Range({ label, value, range, unit = "" }: { label: string; value: number; range: [number, number]; unit?: string }) {
  const ok = value >= range[0] && value <= range[1];
  return <div className="spread small arow"><span>{label}</span><span><b>{fmt(value)}{unit}</b> <span className="dim">/ {fmt(range[0])}–{fmt(range[1])}{unit}</span> <Verdict v={ok ? "ok" : value < range[0] ? "add" : "cut"} /></span></div>;
}


/** Check a page: one web address against the top 10 for one keyword, section by section. Live runs it as a background
 *  job saved for the company, so it carries on when you leave. `ask` is a "Check in detail" from an audited row: it
 *  opens that page's saved check, or starts one. */
const EMPTY_CHECK: Omit<PageCheck, "id" | "url" | "keyword" | "state"> = { score: 0, topAvg: 0, words: { body: 0, headings: 0, paragraphs: 0, bold: 0 }, wordRange: [0, 0], terms: [], exact: { title: 0, h1: 0, body: 0, range: [0, 0] }, partial: { body: 0, range: [0, 0] }, structure: { h1: 0, h2: 0, h2Range: [0, 0], images: 0, imageRange: [0, 0], missingAlt: 0 }, titleLength: 0, metaLength: 0, linkIdeas: [], ttfb: 0, load: 0 };
export const checkRef = (url: string, keyword: string) => `check:${url.trim()}|${keyword.trim().toLowerCase()}`.slice(0, 200);
/** A web address or a path on their site ("yoursite.com/page", "https://…", "/page"); never free text. */
const looksLikeUrl = (u: string) => /^(https?:\/\/)?([a-z0-9-]+\.)+[a-z]{2,}(\/\S*)?$/i.test(u.trim()) || /^\/\S*$/.test(u.trim());
const pathOf = (u: string) => u.trim().replace(/^(https?:\/\/)?(www\.)?[a-z0-9-]+(\.[a-z0-9-]+)+(?=\/|$)/i, "").replace(/\/$/, "") || "/";

export function PageChecks({ ask, open: openFirst }: { ask?: { url: string; keyword: string; at: number }; open?: string }) {
  const s = useStore(); const router = useRouter();
  const live = isLive();
  const tr = useToolRuns("page_check", live);
  const [url, setUrl] = useState(""); const [kw, setKw] = useState("");
  const [err, setErr] = useState("");
  // Demo: a check's id; live: its ref (one saved check per web address and keyword).
  const [openId, setOpenId] = useState<string | null>(live ? null : openFirst ?? s.pageChecks?.[0]?.id ?? null);
  const [copied, setCopied] = useState(false);
  const liveChecks: PageCheck[] = live ? tr.runs.map((x) => {
    const res = tr.resultFor(x.ref) as { check?: Omit<PageCheck, "id" | "state"> } | undefined;
    const [u, k] = x.ref.slice(6).split("|");
    return { ...EMPTY_CHECK, ...(res?.check ?? {}), id: x.ref, url: String(x.input.url ?? u ?? ""), keyword: String(x.input.keyword ?? k ?? ""), state: x.status === "running" ? "running" : "done", score: res?.check?.score ?? x.score ?? 0, ranAt: whenRan(x.doneAt) };
  }) : [];
  const checks = live ? liveChecks : s.pageChecks ?? [];
  const sel = checks.find((c) => c.id === openId);
  const selRun = live ? tr.runFor(openId) : undefined;
  const ready = !live || !!(selRun?.doneId && tr.resultFor(openId));
  const inPlan = sel && !!plannedFor(s, sel.url);
  const { open } = tr;
  useEffect(() => { if (live && openId) void open(openId); }, [live, openId, selRun?.doneId, open]);
  // Back on the page: show the check still running.
  const picked = useRef(false);
  useEffect(() => {
    if (!live || picked.current || !tr.loaded || !tr.runs.length) return; picked.current = true;
    const going = tr.pickUp();
    if (going && !openId) setOpenId(going);
  }, [live, tr.loaded, tr.runs, openId]);

  const start = async (u: string, k: string, again = false) => {
    setErr(""); setCopied(false);
    if (!live) {
      const had = again ? undefined : s.pageChecks?.find((c) => c.keyword === k.trim().toLowerCase() && c.url === pathOf(u));
      if (had) { setOpenId(had.id); return; }
      const redo = again ? s.pageChecks?.find((c) => c.keyword === k.trim().toLowerCase() && c.url === pathOf(u)) : undefined;
      void withCredits("search.page_audit", () => { const id = redo ? act.runPageCheck(u, k, redo.id) : act.runPageCheck(u, k); setOpenId(id); }, { ref: u });
      return;
    }
    const ref = checkRef(u, k); setOpenId(ref);
    const had = tr.runFor(ref);
    if (!again && had && (had.status === "running" || had.doneId)) return;
    const e = await tr.start(ref, { url: u.trim(), keyword: k.trim().toLowerCase(), site: s.context?.site ?? "", market: { country: s.context?.country ?? "", language: s.context?.language ?? "" }, company: s.context?.company ?? "", offerings: s.context?.offerings ?? [] });
    if (e) setErr(e);
  };
  // "Check in detail" from an audited row.
  const asked = useRef(0);
  useEffect(() => {
    if (!ask || ask.at === asked.current || (live && !tr.loaded)) return; asked.current = ask.at;
    setUrl(ask.url); setKw(ask.keyword); void start(ask.url, ask.keyword);
  }, [ask?.at, tr.loaded]);

  const failed = err || (selRun?.status === "failed" ? selRun.error ?? "That didn't work this time. Try again in a few minutes." : "");
  const actions = sel && sel.state !== "running" && ready ? <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
    <button className="btn" onClick={() => void start(sel.url, sel.keyword, true)}>Check again</button>
    {!live && <button className="btn" onClick={() => { act.sharePageCheck(sel.id); setCopied(true); navigator.clipboard?.writeText(`${location.origin}/audit?check=${sel.id}`).catch(() => {}); }}>{copied ? "Link copied" : "Copy share link"}</button>}
    {s.audit?.pages.some((p) => p.url === sel.url) && (inPlan ? <span className="small dim">In your plan</span> : <button className="btn primary" onClick={() => { const id = act.improveFromAudit(sel.url); if (id) router.push(`/content/${id}`); }}>{auditVerb(s, sel.url)}</button>)}
  </div> : null;
  return (
    <div className="col" style={{ gap: 16 }}>
      <form className="formbox paform" title={live ? `Google results in ${s.context?.country}. About 20 seconds.` : `Google results in ${s.context?.country}, on mobile. About a minute.`}
        onSubmit={(e) => { e.preventDefault(); if (looksLikeUrl(url) && kw.trim()) void start(url, kw); }}>
        <label className="pafield"><span className="small">Web address</span><input className="input" id="check-url" placeholder={`${(s.context?.site ?? "yoursite.com").replace(/^https?:\/\//, "").replace(/\/$/, "")}/your-page`} value={url} onChange={(e) => setUrl(e.target.value)} /></label>
        <label className="pafield"><span className="small">Keyword</span><input className="input" placeholder="contract approval software" value={kw} onChange={(e) => setKw(e.target.value)} /></label>
        <span className="pago">{url.trim() && !looksLikeUrl(url) && <span className="tiny" role="alert" style={{ color: "var(--bad)" }}>Type a web address, like yoursite.com/page</span>}<button type="submit" className="btn" disabled={!looksLikeUrl(url) || !kw.trim() || (live && tr.runFor(checkRef(url, kw))?.status === "running")}>Check page</button>{live && <CreditTag action="search.page_audit" />}</span>
      </form>
      {failed && <div className="small" role="alert"><span className="tag warn">Couldn&apos;t check</span> {failed}</div>}
      {checks.length > 0 && <Section title="Recent checks"><div className="tcard"><table className="dt">
        <thead><tr><th>Page</th><th>Keyword</th><th className="num">Score</th><th>Checked</th><th /></tr></thead>
        <tbody>{checks.map((c) => { const run = live ? tr.runFor(c.id) : undefined; const has = !live || !!run?.doneId; return <tr key={c.id} className={c.id === openId ? "on" : undefined}>
          <td><b>{c.url}</b></td><td>{c.keyword}</td>
          <td className="num">{c.state === "running" || !has ? <span className="dim">…</span> : <span className={`tag ${c.score >= 70 ? "good" : c.score >= 50 ? "warn" : "bad"}`}>{c.score}</span>}</td>
          <td className="dim">{c.state === "running" ? <span className="tag mute">Checking…</span> : live ? (run?.doneId ? whenRan(run.doneAt) : <span className="tag warn" title={run?.error}>Didn&apos;t finish</span>) : c.ranAt ? c.ranAt.replace(/,? \d+:\d\d(:\d\d)? ?[AP]M$/, "") : "Today"}</td>
          <td className="num">{(c.state === "running" || has) && <button className="btn small" onClick={() => { setOpenId(c.id); setUrl(c.url); setKw(c.keyword); setCopied(false); setErr(""); }}>{c.state === "running" ? "Watch progress" : "Open check"}</button>}</td>
        </tr>; })}</tbody></table></div></Section>}
      {sel && (sel.state === "running" ? <CheckLoading c={sel} /> : ready ? <>{actions}<CheckReport c={sel} /></> : null)}
    </div>
  );
}

function CheckLoading({ c }: { c: PageCheck }) {
  return (
    <div className="col" style={{ gap: 12 }}>
      <Working>Checking {c.url} against the top 10 for “{c.keyword}” · about a minute · you can leave this page</Working>
      <div className="card row" style={{ gap: 16 }}><Skel w={64} h={64} r={32} /><div className="col" style={{ gap: 8 }}><Skel w={220} h={16} /><Skel w={300} h={11} /></div></div>
      <div className="grid2">{Array.from({ length: 4 }, (_, i) => <SkelChart key={i} h={150} />)}</div>
    </div>
  );
}

function CheckReport({ c }: { c: PageCheck }) {
  const s = useStore(); const live = isLive();
  const sec = (title: string, body: React.ReactNode, tip?: string) => <div className="card col" style={{ gap: 4 }}><b className="small">{tip ? <Tip text={tip}>{title}</Tip> : title}</b>{body}</div>;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="card spread">
        <div className="row" style={{ gap: 16 }}><Ring score={c.score} size={64} /><div><h2 style={{ margin: 0 }}>{c.url.startsWith("/") ? `${s.context?.site}${c.url}` : c.url.replace(/^https?:\/\/(www\.)?/, "")}</h2><div className="small sub">{c.basis ? <>{c.basis} · average {c.topAvg}</> : <>“{c.keyword}” · top 10 average {c.topAvg}</>} · {c.ranAt?.replace(/:\d\d$/, "")}{live && c.wrongPage && <> · <span title={c.wrongPage}>Google ranks another of your pages</span></>}</div></div></div>
      </div>
      <div className="grid2">
        {sec("Terms to use", <>{c.terms.map((t) => <div key={t.term} className="spread small arow"><span>{t.term}</span><span><b>{t.used}</b> <span className="dim">/ {t.min}–{t.max}×</span> <Verdict v={t.action === "keep" ? "ok" : t.action === "add" ? "add" : "cut"} /></span></div>)}</>, "Counts on the top pages for this keyword, compared with this page")}
        {sec("Word count", <><Range label="Body" value={c.words.body} range={c.wordRange} /><div className="spread small arow"><span>Words in headings</span><b>{c.words.headings}</b></div><div className="spread small arow"><span>Paragraphs</span><b>{c.words.paragraphs}</b></div><div className="spread small arow"><span>Bold</span><b>{c.words.bold}</b></div></>)}
        {sec("Exact keyword", <><div className="spread small arow"><span>In the title</span><Verdict v={c.exact.title ? "ok" : "add"} /></div><div className="spread small arow"><span>In the H1</span><Verdict v={c.exact.h1 ? "ok" : "add"} /></div><Range label="In the body" value={c.exact.body} range={c.exact.range} /></>, `“${c.keyword}” word for word`)}
        {sec("Partial keyword", <Range label="In the body" value={c.partial.body} range={c.partial.range} />, "Words from the keyword used on their own")}
        {sec("Page structure", <><div className="spread small arow"><span>H1</span><span><b>{c.structure.h1}</b> <span title={c.structure.h1 === 1 ? undefined : "Use exactly one H1"}><Verdict v={c.structure.h1 === 1 ? "ok" : "fix"} /></span></span></div><Range label="H2 headings" value={c.structure.h2} range={c.structure.h2Range} /><Range label="Images" value={c.structure.images} range={c.structure.imageRange} /><div className="spread small arow"><span>Images missing alt text</span><span><b>{c.structure.missingAlt}</b> <Verdict v={c.structure.missingAlt ? "add" : "ok"} /></span></div></>)}
        {sec("Title and meta description", <><div className="spread small arow"><span>Title tag</span><span>{c.titleLength} characters <span title="Aim for 30–60 characters"><Verdict v={c.titleLength >= 30 && c.titleLength <= 60 ? "ok" : c.titleLength < 30 ? "add" : "cut"} /></span></span></div><div className="spread small arow"><span>Meta description</span><span>{c.metaLength ? `${c.metaLength} characters` : "missing"} <span title="Aim for 120–160 characters"><Verdict v={!c.metaLength ? "add" : c.metaLength >= 120 && c.metaLength <= 160 ? "ok" : c.metaLength < 120 ? "add" : "cut"} /></span></span></div></>)}
        {!live && sec("Internal links", c.linkIdeas.length ? <>{c.linkIdeas.map((l) => <div key={l.from} className="well small" style={{ marginTop: 4 }}>On <b>{l.from}</b>, link “{l.anchor}”</div>)}</> : <div className="small dim">None missing</div>, "Pages on your site that should link here")}
        {!live && sec("Speed", <><div className="spread small arow"><span><Tip text="Time to first byte: how fast the server answers">Server response</Tip></span><span>{c.ttfb.toFixed(1)}s <span title="Aim for under 0.8s"><Verdict v={c.ttfb <= 0.8 ? "ok" : "fix"} /></span></span></div><div className="spread small arow"><span>Load time</span><span>{c.load.toFixed(1)}s <span title="Aim for under 2.5s"><Verdict v={c.load <= 2.5 ? "ok" : "fix"} /></span></span></div></>)}
      </div>
    </div>
  );
}

// ---------------------------------------------------------------------------------------------------------- SERP Analyzer
const FACTORS = [
  ["words", "Words", "Words in the page body"], ["headings", "Headings", "H2–H4 headings"], ["images", "Images", "Images on the page"],
  ["h2", "H2s", "H2 headings"], ["exact", "Exact keyword", "Times the exact keyword is used"], ["partial", "Partial keyword", "Times words from the keyword are used, not in the exact phrase"],
  ["density", "Keyword density (%)", "Exact keyword uses per 100 words"], ["aboveFold", "Words above the fold", "Words visible before scrolling"],
  ["links", "Links", "Links on the page (internal and external)"], ["altKw", "Alt text with keyword", "Images whose alt text has the keyword"],
  ["refDomains", "Referring domains", "Sites linking to the page"], ["authority", "Site strength", "0–100, from links to the whole site"],
  ["titleLength", "Title length", "Characters in the title tag"], ["load", "Load time (s)", "Seconds until the main content shows"],
] as const;
const DEC = new Set(["load", "density"]);
type Factor = (typeof FACTORS)[number][0];
const hashS = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };

type TopRow = { pos: number; domain: string; url: string; title: string; mine: boolean; readable: boolean; strength: number | null; refDomains: number | null; traffic: number; keywords: number; words: number; score: number };

export function AnalyzeSearch() {
  const s = useStore();
  const known = [...new Set([...s.pages.map((p) => p.keyword), ...s.candidates.map((c) => c.keyword)])];
  // From More tools: /tools/serp?q=<keyword> arrives with the keyword filled in.
  const [kw, setKw] = useState(""); useEffect(() => { const q = new URLSearchParams(location.search).get("q"); if (q) setKw(q); }, []);
  const [run, setRun] = useState<string | null>(null);
  const [factor, setFactor] = useState<Factor>("words");
  const [tab, setTab] = useState<"pages" | "keywords" | "questions" | "words">("pages");
  const [hidden, setHidden] = useState(true);
  // Live: the real top 10 from the server; the demo below makes its numbers from the keyword.
  // Each analysis is a background job saved for the company, so leaving the page loses nothing.
  const live = isLive();
  const tr = useToolRuns("serp", live);
  const [err, setErr] = useState("");
  const cur = tr.runFor(run);
  const loading = cur?.status === "running";
  const data = live ? (tr.resultFor(run) as SerpOverview | undefined) ?? null : null;
  // Back on the page: pick up the analysis still running.
  const picked = useRef(false);
  useEffect(() => {
    if (picked.current || !tr.loaded || !tr.runs.length) return; picked.current = true;
    const going = tr.pickUp();
    if (going && !run) { setRun(going); setKw(going); }
  }, [tr.loaded, tr.runs, run]);
  const { open } = tr;
  useEffect(() => { if (run) void open(run); }, [run, cur?.doneId, open]);
  const c = [...s.pages, ...s.candidates].find((x) => x.keyword === run);
  const r = live ? data?.research ?? null : run && cur?.doneId ?((c && "research" in c ? (c as { research?: ReturnType<typeof demoResearch> }).research : undefined) ?? demoResearch(run, c?.ranks, s.context?.site)) : null;
  // Per page. "Hidden content" = text in tabs, accordions and collapsed FAQs; off, it's left out of the counts.
  const rows: SerpFactorRow[] = live ? data?.rows ?? [] : r ? r.serp.map((x) => { const h = (k: string) => hashS(x.url + k); const hid = x.readable ? Math.round(x.words * (h("hid") % 18) / 100) : 0; const words = hidden ? x.words : x.words - hid; const exact = x.readable ? Math.max(1, Math.round(words / (180 + (h("e") % 160)))) : 0;
    return { ...x, words, hid, images: 1 + (h("") % 9), titleLength: x.title.length, load: 1.2 + (h("l") % 30) / 10, h2: Math.max(3, Math.round(x.headings * 0.6)), exact, partial: exact * 2 + (h("p") % 9), density: Math.round((exact / Math.max(1, words)) * 1000) / 10, aboveFold: x.readable ? 40 + (h("f") % 120) : 0, links: 15 + (h("k") % 90), altKw: h("a") % 4, score: x.readable ? 55 + (h("s") % 35) : 0 }; }) : [];
  const val = (x: (typeof rows)[number]) => Number((x as unknown as Record<string, number>)[factor] ?? 0);
  const readable = rows.filter((x) => x.readable && !x.mine);
  // Does this factor go with ranking higher here? Spearman-style: compare the top half with the bottom half.
  const topHalf = readable.slice(0, Math.ceil(readable.length / 2)); const bottom = readable.slice(Math.ceil(readable.length / 2));
  const avg = (a: typeof readable) => a.reduce((n, x) => n + val(x), 0) / Math.max(1, a.length);
  const diff = avg(bottom) ? (avg(topHalf) - avg(bottom)) / avg(bottom) : 0;
  const better = factor === "load" ? -diff : diff;
  const strength = Math.abs(diff) > 0.25 ? "strong" : Math.abs(diff) > 0.1 ? "some" : "none";
  const max = Math.max(...rows.map(val), 1);
  const mine = rows.find((x) => x.mine);
  const volume = c?.volume ?? 200 + (hash(run ?? "") % 2400);
  const top: TopRow[] = live ? data?.top ?? [] : rows.map((x) => { const domain = x.url.split("/")[2]!.replace("www.", ""); return { pos: x.pos, domain, url: x.url.replace(/^https?:\/\/(www\.)?/, ""), title: x.title, mine: !!x.mine, readable: x.readable, strength: x.authority, refDomains: x.refDomains, traffic: Math.round(volume * ctr(x.pos) * (1.4 + (hashS(x.url + "t") % 160) / 100)), keywords: Math.round((8 + (hashS(x.url + "kw") % 120)) * (0.5 + (x.authority ?? 0) / 60)), words: x.readable ? x.words : 0, score: x.score }; });
  /** Analyze (charged once, on the server in live); `again` re-reads a search that already has a saved analysis. */
  const analyze = async (kk: string) => {
    setErr("");
    if (!live) { void withCredits("search.serp_analyze", () => { void tr.start(kk, {}); }, { ref: kk }); return; }
    const e = await tr.start(kk, { keyword: kk, site: s.context?.site ?? "", market: { country: s.context?.country ?? "", language: s.context?.language ?? "" } });
    if (e) setErr(e);
  };
  // A search with a saved (or running) analysis opens it without paying again.
  const go = (k: string, again = false) => {
    const kk = k.trim().toLowerCase(); if (!kk) return;
    setKw(kk); setRun(kk); setErr("");
    const had = tr.runFor(kk);
    if (!again && had && (had.status === "running" || had.doneId)) return;
    void analyze(kk);
  };
  const failed = err || (cur?.status === "failed" ? cur.error ?? "That didn't work this time. Try again in a few minutes." : "");
  const recent = tr.runs.length > 0 && <RecentRuns title="Recent analyses" what="Keyword" runs={tr.runs} on={run} label={(x) => x.ref} onOpen={(x) => go(x.ref)} />;
  // Live has no link, speed or hidden-text data yet, so those factors and columns are left out rather than shown as 0.
  const factors = live ? FACTORS.filter((f) => !["refDomains", "authority", "load"].includes(f[0])) : FACTORS;
  const showHidden = hidden && !live;
  return (
    <div className="col" style={{ gap: 16 }}>
      <div title={`The top 10 in Google, ${s.context?.country}, read page by page.`}>
        <div className="row"><input className="input" aria-label="Keyword" style={{ width: 360 }} list="kwlist" placeholder="Keyword" value={kw} onChange={(e) => setKw(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && kw.trim()) go(kw); }} /><datalist id="kwlist">{known.map((k) => <option key={k} value={k} />)}</datalist><button className={`btn ${kw.trim() ? "primary" : ""}`} disabled={!kw.trim() || tr.runFor(kw.trim().toLowerCase())?.status === "running"} onClick={() => go(kw)}>Analyze</button>{live && <CreditTag action="search.serp_analyze" />}</div>
      </div>
      {!run && (recent || <Empty icon="serp" title="Pick a search" text="See what the top 10 have in common" action={known.length ? <div className="row" style={{ gap: 8, justifyContent: "center" }}>{known.slice(0, 3).map((k) => <button key={k} className="chip kwchip" onClick={() => go(k)}>{k}</button>)}</div> : undefined} />)}
      {run && loading && <>
        <Working>Analyzing “{run}” · about a minute · you can leave this page</Working>
        <SkelTable rows={10} cols={8} />
        <SkelChart h={240} />
      </>}
      {run && failed && !loading && (r ? <div className="small" role="alert"><span className="tag warn">Couldn&apos;t analyze again</span> {failed} <button className="btn small" onClick={() => go(run, true)}>Try again</button></div>
        : <Empty icon="serp" title="Couldn't analyze this search" text={failed} action={<button className="btn small" onClick={() => go(run, true)}>Try again</button>} />)}
      {r && !loading && <>
        <Section title={<>Top 10 for “{run}”</>} action={<span className="row small" style={{ gap: 12 }}><span className="dim">{mine ? `You're #${mine.pos}` : "You're not in the top 10"} · analyzed {whenRan(cur?.doneAt)}</span><button className="btn small" onClick={() => go(run ?? "", true)}>Analyze again</button></span>}><TopTable rows={top} live={live} /></Section>
        <Section title="Factors">
        <div className="card col" style={{ gap: 12 }}>
          <div className="row serptools">
            <label className="row small" style={{ gap: 8 }}><span className="dim">Factor</span><select className="input" aria-label="Factor" style={{ width: 220 }} value={factor} title={FACTORS.find((f) => f[0] === factor)?.[2]} onChange={(e) => setFactor(e.target.value as Factor)}>{factors.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select></label>
            <span className="grow" />
            {!live && <label className="row small" title="Text in tabs, accordions and collapsed FAQs. Google reads it; untick to count only what shows on load."><input type="checkbox" checked={hidden} onChange={(e) => setHidden(e.target.checked)} />Count hidden text</label>}
          </div>
          <div className="spread"><b>{FACTORS.find((f) => f[0] === factor)![1]} by position</b>
            <span className={`tag ${strength === "none" ? "mute" : better > 0 ? "good" : "warn"}`} title="A pattern in 10 pages, not a rule">{strength === "none" ? "No clear pattern" : better > 0 ? `Higher ranks: ${factor === "load" ? "faster" : "more"}` : `Higher ranks: ${factor === "load" ? "slower" : "less"}`}</span></div>
          <div className="serpbars">{rows.map((x) => <div key={x.url} className={`sbar${x.mine ? " mine" : ""}${!x.readable ? " off" : ""}`} title={`${x.url} · ${val(x)}`}><span className="v">{x.readable ? (DEC.has(factor) ? val(x).toFixed(1) : fmt(val(x))) : "—"}</span><i style={{ height: `${x.readable ? (val(x) / max) * 150 : 4}px` }} /><span className="p">#{x.pos}</span><span className="d">{x.url.split("/")[2]!.replace("www.", "").split(".")[0]}</span></div>)}</div>
          <div className="tiny dim" title="Gray bars couldn't be read">Top 5 average <b>{DEC.has(factor) ? avg(readable.slice(0, 5)).toFixed(1) : fmt(Math.round(avg(readable.slice(0, 5))))}</b>{mine ? <> · yours (#{mine.pos}) <b>{DEC.has(factor) ? val(mine).toFixed(1) : fmt(val(mine))}</b></> : null}</div>
        </div>
        </Section>
        <Section>
        <div className="tabs" style={{ marginBottom: 12 }}>{([["pages", "On-page"], ["keywords", "Shared keywords"], ["questions", "Questions"], ["words", "Common words"]] as const).filter(([k]) => !live || k !== "keywords").map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}</div>
        <div className="tcard">
          {tab === "pages" && <div style={{ overflowX: "auto" }}><table className="dt ah"><thead><tr><th className="rank">#</th><th>Page</th><th className="num">Words</th><th className="num">H2s</th><th className="num">Exact</th><th className="num">Partial</th><th className="num">Density</th><th className="num"><Tip text="Words visible before scrolling">Above fold</Tip></th><th className="num">Images</th><th className="num"><Tip text="Images whose alt text has the keyword">Alt</Tip></th><th className="num">Links</th>{showHidden && <th className="num"><Tip text="Words in tabs, accordions and collapsed FAQs">Hidden</Tip></th>}</tr></thead>
            <tbody>{rows.map((x) => <tr key={x.url} className={x.mine ? "me" : ""}><td className="rank">{x.pos}</td><td style={{ maxWidth: 260 }}><span className="site"><Favicon domain={x.url.split("/")[2]!} /><span className="lnk ellip" title={x.url}>{x.url.split("/")[2]!.replace("www.", "")}{x.mine ? " · you" : ""}</span></span></td>{x.readable ? <><td className="num">{fmt(x.words)}</td><td className="num">{x.h2}</td><td className="num">{x.exact}</td><td className="num">{x.partial}</td><td className="num">{x.density.toFixed(1)}%</td><td className="num">{x.aboveFold}</td><td className="num">{x.images}</td><td className="num">{x.altKw}</td><td className="num">{x.links}</td>{showHidden && <td className="num dim">{fmt(x.hid)}</td>}</> : <td colSpan={showHidden ? 10 : 9} className="small dim">Couldn&apos;t be read (blocked or behind a login)</td>}</tr>)}</tbody></table></div>}
          {tab === "keywords" && <table className="dt ah"><thead><tr><th>Keyword</th><th className="num">SV</th><th className="num"><Tip text="How many of the top 10 also rank for it">Top 10 ranking</Tip></th></tr></thead><tbody>{[run!, ...(c?.related ?? []), ...r.terms.slice(1, 6).map((t) => t.term)].filter((k, i, a) => a.indexOf(k) === i).map((k, i) => <tr key={k}><td><span className="lnk">{k}</span></td><td className="num">{fmt(i === 0 ? c?.volume ?? 0 : 40 + (hashS(k) % 900))}</td><td className="num">{10 - Math.min(8, i + (hashS(k) % 3))} of 10</td></tr>)}</tbody></table>}
          {tab === "questions" && live && <table className="dt ah"><thead><tr><th>Question</th></tr></thead><tbody>{r.questions.map((q) => <tr key={q}><td>{q}</td></tr>)}</tbody></table>}
          {tab === "questions" && !live && <table className="dt ah"><thead><tr><th>Question</th><th className="num">SV</th><th className="num">Top 10 answering</th></tr></thead><tbody>{r.questions.map((q) => <tr key={q}><td>{q}</td><td className="num">{questionVolume(q)}</td><td className="num">{3 + (hashS(q) % 7)} of 10</td></tr>)}</tbody></table>}
          {tab === "words" && live && <table className="dt ah"><thead><tr><th>Word or phrase</th><th className="num"><Tip text="Typical uses on one top page">Times on top pages</Tip></th></tr></thead><tbody>{r.terms.map((t) => <tr key={t.term}><td style={{ fontWeight: 500 }}>{t.term}</td><td className="num">{t.min}–{t.max}×</td></tr>)}</tbody></table>}
          {tab === "words" && !live && <table className="dt ah"><thead><tr><th>Word or phrase</th><th className="num">Times on top pages</th><th className="num">Pages using it</th></tr></thead><tbody>{r.terms.map((t) => <tr key={t.term}><td style={{ fontWeight: 500 }}>{t.term}</td><td className="num">{t.min}–{t.max}×</td><td className="num">{Math.min(10, 4 + (hashS(t.term) % 7))} of 10</td></tr>)}</tbody></table>}
        </div>
        </Section>
      </>}
      {run && recent}
    </div>
  );
}

/** The screen's saved runs, newest first: open one to see its result again (nothing is charged). */
export function RecentRuns({ title, what, runs, on, label, sub, onOpen }: { title: string; what: string; runs: ToolRun[]; on?: string | null; label: (r: ToolRun) => ReactNode; sub?: (r: ToolRun) => ReactNode; onOpen: (r: ToolRun) => void }) {
  return (
    <Section title={title}><div className="tcard"><table className="dt">
      <thead><tr><th>{what}</th>{sub && <th>Keyword</th>}<th>Ran</th><th /></tr></thead>
      <tbody>{runs.map((x) => <tr key={x.ref} className={x.ref === on ? "on" : undefined}>
        <td><b>{label(x)}</b></td>{sub && <td>{sub(x)}</td>}
        <td className="dim">{x.status === "running" ? <span className="tag mute">Running…</span> : x.status === "failed" && !x.doneId ? <span className="tag warn" title={x.error}>Didn&apos;t finish</span> : whenRan(x.doneAt ?? x.startedAt)}</td>
        <td className="num">{(x.status === "running" || x.doneId) && <button className="btn small" onClick={() => onOpen(x)}>{x.status === "running" ? "Watch progress" : "Open"}</button>}</td>
      </tr>)}</tbody></table></div></Section>
  );
}

/** SERP overview: the top 10 with each page's strength, links, traffic and how well it covers the topic. */
function TopTable({ rows, live }: { rows: TopRow[]; live?: boolean }) {
  const { sorted, Th } = useSort(rows, "pos", 1);
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><Th k="pos" num>#</Th><Th k="domain">Page</Th>{!live && <><Th k="strength" num tip="0–100, from the sites linking to the whole site">Strength</Th><Th k="refDomains" num tip="Sites linking to this page">Ref. domains</Th><Th k="traffic" num tip="Estimated visits a month from Google">Traffic</Th><Th k="keywords" num tip="Searches this page ranks for">Keywords</Th></>}<Th k="words" num tip="Words in the page body">Words</Th><Th k="score" num tip="Content Score: how well the page covers what the top pages cover, 0–100">Score</Th></tr></thead>
      <tbody>{sorted.map((x) => (
        <tr key={x.url} className={x.mine ? "me" : ""}>
          <td className="num rank">{x.pos}</td>
          <td className="serppage"><span className="site"><Favicon domain={x.domain} size={18} /><span><a className="lnk ellip" href={`https://${x.url}`} target="_blank" rel="noreferrer" title={x.title}>{x.title}</a><span className="sub ellip" title={x.url}>{x.url}{x.mine && <span className="tag mute" style={{ marginLeft: 8 }}>You</span>}</span></span></span></td>
          {!live && <>
          <td className="num"><Strength n={x.strength ?? 0} /></td>
          <td className="num">{fmt(x.refDomains ?? 0)}</td>
          <td className="num">{fmt(x.traffic)}</td>
          <td className="num">{fmt(x.keywords)}</td>
          </>}
          <td className="num">{x.readable ? fmt(x.words) : <span className="dim" title="Couldn't be read (blocked or behind a login)">–</span>}</td>
          <td className="num">{x.readable ? <Score n={x.score} /> : <span className="dim">–</span>}</td>
        </tr>))}</tbody>
    </table></div>
  );
}
