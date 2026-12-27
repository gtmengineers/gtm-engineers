"use client";
import { everyVisible } from "@/lib/poll";
// Content Audit. "Your pages" scores every page on the site against the top 10 for its main keyword
// (Recommendations first); "Check a page" audits one URL for one keyword, section by section.
// "Improve this page" sends a page into the same brief → draft → review → publish flow as a new one.
import Link from "next/link";
import { LiveEmpty } from "@/components/live-empty";
import { isLive } from "@/lib/mode";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { pollJobs, startJob } from "@/lib/search-live";
import { Drawer, fmt, Ring, Shell } from "@/components/shell";
import { downloadCsv } from "@/lib/csv";
import { act, AUDIT_LIMIT, auditVerb, canRewrite, plannedFor, useStore } from "@/lib/store";
import type { SitePage } from "@/lib/types";
import { Empty, PageHeader, SkelStrip, SkelTable, Status, Working } from "@/components/ui";
import { Icon } from "@/components/icons";
import { Delta, MetricStrip } from "@/components/datatable";
import { AuditTable, auditRows } from "@/components/search-tables";
import { PageChecks } from "@/components/audit-tools";

/** "Check one page" as the "Checked pages" view (old /tools/audit links redirect here). */
type CheckView = { on: boolean; show: (on: boolean) => void; detail: (url: string, keyword: string) => void; ask?: { url: string; keyword: string; at: number }; shared?: string };
function useCheckView(): CheckView {
  const [on, setOn] = useState(false);
  const [ask, setAsk] = useState<CheckView["ask"]>();
  const [shared, setShared] = useState<string>();
  useEffect(() => {
    const p = new URLSearchParams(location.search);
    if (p.get("view") === "check" || p.get("check")) setOn(true);
    if (p.get("check")) setShared(p.get("check")!);
  }, []);
  const show = useCallback((v: boolean) => { setOn(v); history.replaceState(null, "", v ? "/audit?view=check" : "/audit"); }, []);
  const detail = useCallback((url: string, keyword: string) => { setAsk({ url, keyword, at: Date.now() }); show(true); }, [show]);
  return { on, show, detail, ask, shared };
}
const focusCheck = () => setTimeout(() => document.getElementById("check-url")?.focus(), 50);

/** The "Checked pages" view when there's no audit to show yet: the header, the two views, and the checks. */
function ChecksOnly({ cv, actions }: { cv: CheckView; actions?: ReactNode }) {
  return (
    <><PageHeader title="Content audit" sub="One page against the top 10 for its keyword" actions={actions} />
      <div className="rbar"><div className="tabs" style={{ marginBottom: 0 }}><button onClick={() => cv.show(false)}>Your pages</button><button className="on">Checked pages</button></div></div>
      <PageChecks ask={cv.ask} open={cv.shared} /></>
  );
}

export default function AuditPage() {
  const cv = useCheckView();
  const router = useRouter();
  if (isLive()) return <Shell><LiveAudit cv={cv} /></Shell>;
  return (
    <Shell>
      <YourPages cv={cv} onImprove={(url, plan) => { const id = act.improveFromAudit(url, true, plan); if (id) router.push(`/content/${id}`); }} />
    </Shell>
  );
}


// ---- live: the audit is a job on the server; the last result comes back on reload ---------------------------------
type LiveResult = { pages: SitePage[]; ranAt: string; skipped?: number };
const connectEmpty = (heading: string, retry: () => void) => <LiveEmpty title="Content audit" icon="audit" heading={heading} text="Scores every page on your site against the top results and shows what to fix first." extra={<div className="row"><Link className="btn primary" href="/connections#search-console">{heading}</Link><button className="btn" onClick={retry}>Audit my pages</button></div>} />;

function LiveAudit({ cv }: { cv: CheckView }) {
  const s = useStore(); const router = useRouter();
  const [res, setRes] = useState<LiveResult | null>(null);
  const [job, setJob] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);

  useEffect(() => {
    fetch("/api/search/audit", { cache: "no-store" }).then((r) => r.json()).then((j) => {
      if (!alive.current) return;
      if (j.audit) { setRes(j.audit); act.setAuditPages(j.audit.pages, j.audit.ranAt); } if (j.running) setJob(j.running.id); else if (j.error) setError(j.error);
    }).catch(() => {}).finally(() => { if (alive.current) setLoaded(true); });
  }, []);

  useEffect(() => {
    if (!job) return;
    return everyVisible(async () => {
      const r = await pollJobs([job]); const j = r?.[0];
      if (!alive.current || !j) return;
      if (j.status === "done") { setRes(j.result); act.setAuditPages(j.result.pages, j.result.ranAt); setError(null); setJob(null); }
      else if (j.status === "failed" || j.status === "waiting_ai") { setError(j.error ?? "That didn't work this time. Try again in a few minutes."); setJob(null); }
    }, 4000);
  }, [job]);

  const run = useCallback(async () => {
    const site = s.context?.site ?? "";
    if (!site) { setError("Add your website first"); return; }
    setError(null); setJob("");
    const r = await startJob("audit", "audit", { site, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" }, limit: AUDIT_LIMIT });
    if ("id" in r) setJob(r.id); else { setJob(null); setError(r.error); }
  }, [s.context?.site, s.context?.country, s.context?.language]);

  if (cv.on && (!res || job !== null)) return <ChecksOnly cv={cv} actions={job === null ? <button className="btn" onClick={run}>Audit my pages</button> : undefined} />;
  if (!loaded) return <><PageHeader title="Content audit" /><div className="col sx-load"><SkelStrip n={4} /><SkelTable rows={6} cols={8} /></div></>;
  if (job !== null) return (
    <><PageHeader title="Content audit" sub="Checking your pages" />
      <div className="col sx-load"><SkelStrip n={4} /><Working>Scoring {AUDIT_LIMIT} pages against the top results · a few minutes</Working><SkelTable rows={6} cols={8} /></div></>
  );
  if (error && /connect search console|reconnect search console/i.test(error)) return connectEmpty(/reconnect/i.test(error) ? "Reconnect Search Console" : "Connect Search Console", run);
  const failed = error ? <div className="axskip" role="alert"><span>{error}</span><button className="btn small" onClick={run}>Try again</button></div> : null;
  if (!res) return (
    <><PageHeader title="Content audit" />{failed}
      <Empty icon="audit" title={nearAsked() ? "Pages ranking 11 to 20" : "No audit yet"} text={nearAsked() ? `Audit your top ${AUDIT_LIMIT} pages once and we list the ones at positions 11 to 20, each with what to change.` : `Score your top ${AUDIT_LIMIT} pages against the top results.`} action={<div className="row"><button className="btn primary" onClick={run}>Audit my pages</button><button className="btn" onClick={() => { cv.show(true); focusCheck(); }}>Check a page</button></div>} /></>
  );
  return <YourPages cv={cv} live={{ audit: { state: "done", ranAt: res.ranAt, pages: res.pages }, skipped: res.skipped ?? 0, onRun: run, banner: failed }} onImprove={(url, plan) => { const id = act.improveFromAudit(url, true, plan); if (id) router.push(`/content/${id}`); }} />;
}

/** Overview's "Push pages onto page one" opens /audit?tab=near. */
const nearAsked = () => typeof location !== "undefined" && new URLSearchParams(location.search).get("tab") === "near";

type LiveProps = { audit: NonNullable<ReturnType<typeof useStore>["audit"]>; skipped: number; onRun: () => void; banner: ReactNode };
function YourPages({ onImprove, cv, live }: { onImprove: (url: string, plan?: { changes: string[]; notes: string }) => void; cv: CheckView; live?: LiveProps }) {
  const s = useStore();
  const [tab, setTab] = useState<"rec" | "near" | "all">("rec");
  // Overview's "Push pages onto page one" opens /audit?tab=near: the pages at 11–20.
  useEffect(() => { if (new URLSearchParams(location.search).get("tab") === "near") setTab("near"); }, []);
  const [q, setQ] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const a = live ? live.audit : s.audit; const sc = live ? true : s.connections.searchConsole;
  const pages = a?.pages ?? [];
  const rows = useMemo(() => auditRows(pages, !!live), [pages, live]);
  const runAudit = live ? live.onRun : () => act.runAudit();
  const inPlan = (url: string) => plannedFor(s, url);
  const sel = pages.find((p) => p.url === open);
  if (cv.on && (!a || a.state === "running")) return <ChecksOnly cv={cv} actions={!a ? <button className="btn" onClick={runAudit}>Audit my pages</button> : undefined} />;
  if (!a) return (
    <><PageHeader title="Content audit" />
    <Empty icon="audit" title={nearAsked() ? "Pages ranking 11 to 20" : "No audit yet"} text={nearAsked() ? "Audit your pages once and we list the ones at positions 11 to 20, each with what to change." : "Score every page against the top 10."} action={<div className="row"><button className="btn primary" onClick={runAudit}>Audit my pages</button><button className="btn" onClick={() => { cv.show(true); focusCheck(); }}>Check a page</button>{!sc && <Link className="btn" href="/search/settings?tab=integrations">Connect Search Console</Link>}</div>} /></>
  );
  if (a.state === "running") return (
    <><PageHeader title="Content audit" sub="Checking your pages" />
      <div className="col sx-load"><SkelStrip n={4} /><Working>Checking your pages against the top 10 · about a minute</Working><SkelTable rows={6} cols={sc ? 8 : 5} /></div></>
  );
  const skipped = (url: string) => !!s.auditChoices?.[url]?.skipped;
  const rec = rows.filter((r) => r.gain > 0 && !skipped(r.url));
  // Page two: from Search Console (the audit's positions), else the weekly tracked ranks of your published pages.
  const onPage2 = (n?: number | null) => n != null && Math.round(n) >= 11 && Math.round(n) <= 20;
  const near = rows.filter((r) => onPage2(r.position));
  const tracked = near.length ? [] : s.pages.filter((p) => p.state === "published" && p.url && onPage2(p.ranks?.you)).sort((x, y) => (x.ranks!.you ?? 99) - (y.ranks!.you ?? 99));
  const base = tab === "rec" ? rec : tab === "near" ? near : rows;
  const list = base.filter((r) => !q || `${r.title} ${r.url} ${r.keyword}`.toLowerCase().includes(q.toLowerCase()));
  const scored = pages.filter((p) => !p.unscored);
  const avg = scored.length ? Math.round(scored.reduce((n, p) => n + p.score, 0) / scored.length) : 0;
  const topAvg = scored.length ? Math.round(scored.reduce((n, p) => n + p.topAvg, 0) / scored.length) : 0;
  const clicks = rows.reduce((n, r) => n + r.clicks, 0);
  const clickTrend = rows.length ? rows[0]!.trend.map((_, i) => rows.reduce((n, r) => n + r.trend[i]!, 0)) : [];
  const clickChange = clickTrend.length ? Math.round(((clickTrend.at(-1)! - clickTrend[0]!) / Math.max(1, clickTrend[0]!)) * 100) : 0;
  const gain = rec.reduce((n, r) => n + r.gain, 0);
  return (
    <>
      <PageHeader title="Content audit" sub={`${pages.length} pages · checked ${live ? new Date(a.ranAt ?? "").toLocaleDateString("en-US", { day: "numeric", month: "short" }) : a.ranAt?.split(",")[0] ?? ""} · last 28 days${live?.skipped ? ` · ${live.skipped} couldn't be read` : ""}`}
        actions={<><button className="btn" onClick={() => downloadCsv("content-audit", ["Title", "URL", "Main keyword", "Content Score", "Position", "Clicks", "Impressions", "CTR"], pages.map((p) => [p.title, p.url, p.keyword, p.score, p.position ?? "", p.clicks, p.impressions, p.impressions ? (p.clicks / p.impressions * 100).toFixed(1) + "%" : ""]))}>Export CSV</button><button className="btn" onClick={() => { cv.show(true); focusCheck(); }}>Check another page</button></>} />
      {live?.banner}
      <div className="sx-strip"><MetricStrip items={[
        { label: "Pages", value: pages.length, sub: `${rec.length} to optimize` },
        { label: <span title="Content Score, 0–100">Avg score</span>, value: avg, sub: `Top pages ${topAvg}` },
        ...(sc ? [live ? { label: "Clicks", value: fmt(clicks), sub: "last 28 days" } : { label: "Clicks", value: fmt(clicks), spark: clickTrend, sub: <Delta n={clickChange} pct /> }] : []),
        { label: <span title={live ? "Extra visits a month if every page reaches the top pages' score, roughly; searches estimated from impressions" : "Extra visits a month if every page reaches the top pages' score, roughly"}>Could gain</span>, value: `+${fmt(gain)}`, sub: "visits / month" },
      ]} /></div>
      <div className="rbar">
        <div className="tabs" style={{ marginBottom: 0 }}>{([["rec", "To optimize", rec.length], ["near", "Page two", near.length || tracked.length], ["all", "All pages", rows.length]] as const).map(([k, l, n]) => <button key={k} className={tab === k && !cv.on ? "on" : ""} onClick={() => { setTab(k); cv.show(false); }}>{l} <span className="dim">{n}</span></button>)}
          <button className={cv.on ? "on" : ""} onClick={() => cv.show(true)}>Checked pages</button></div>
        {!cv.on && <div className="row"><input className="input" aria-label="Search pages" placeholder="Search pages" value={q} onChange={(e) => setQ(e.target.value)} />
          <button className="btn ghost small" onClick={runAudit}><Icon name="history" size={13} />Re-check pages</button></div>}</div>
      {cv.on ? <PageChecks ask={cv.ask} open={cv.shared} />
        : tab === "near" && !near.length ? (tracked.length ? <div className="tcard"><table className="dt"><thead><tr><th>Page</th><th>Keyword</th><th className="num"><span title="From the weekly rank check (connect Search Console for every page)">Position</span></th><th /></tr></thead><tbody>{tracked.map((p) => <tr key={p.id}><td><div style={{ fontWeight: 600 }}>{p.outline?.title ?? p.keyword}</div><div className="tiny dim">{p.url}</div></td><td className="small">{p.keyword}</td><td className="num">#{p.ranks!.you}</td><td style={{ textAlign: "right" }}><button className="btn small" title="This page against the top 10 for its keyword, with what to change" onClick={() => cv.detail(p.url!, p.keyword)}>Optimize</button></td></tr>)}</tbody></table></div>
          : <Empty icon="check2" title="No pages at 11 to 20" text={sc ? "None of your pages sits on page two right now." : "Connect Search Console to see every page's position."} action={sc ? <button className="btn" onClick={() => setTab("all")}>See all pages</button> : <Link className="btn" href="/connections#search-console">Connect Search Console</Link>} />)
        : tab === "rec" && rec.length === 0 ? <Empty icon="check2" title="Every page is in good shape" text="Each page scores close to the top 10." action={<button className="btn" onClick={() => setTab("all")}>See all pages</button>} />
        : list.length === 0 ? <Empty icon="search" title="No pages match" action={<button className="btn" onClick={() => setQ("")}>Clear search</button>} />
        : <AuditTable rows={list} sc={!!sc} init={tab === "rec" ? "gain" : "score"} onOpen={setOpen} action={(r) => { const planned = inPlan(r.url); return r.unscored ? null : <span className="row" style={{ gap: 6, justifyContent: "flex-end", flexWrap: "nowrap" }}><button className="btn small ghost" title="Every section of this page against the top 10 for its keyword" onClick={() => cv.detail(r.url, r.keyword)}>Check in detail</button>{planned ? <Link className="btn small ghost" href={`/content/${planned.id}`}>Open in plan</Link> : <button className="btn small" onClick={() => onImprove(r.url)}>{auditVerb(s, r.url)}</button>}</span>; }} />}
      {sel && <Drawer onClose={() => setOpen(null)}><AuditDetail p={sel} live={!!live} planned={inPlan(sel.url)} onDetail={() => { setOpen(null); cv.detail(sel.url, sel.keyword); }} onPlan={(plan, rewrite) => { act.improveFromAudit(sel.url, false, plan, rewrite); setOpen(null); }} onEditor={(plan) => onImprove(sel.url, plan)} /></Drawer>}
    </>
  );
}

/** One page's audit: changes you can switch off, plus notes for Claude. Choices are remembered per page. */
type Change = { id: string; group: string; text: ReactNode; plain: string; info?: boolean };
function changesFor(p: SitePage): Change[] {
  const out: Change[] = [];
  if (p.unscored) return out;                                   // no target search, so nothing to compare against
  const add = (have: number, [lo, hi]: [number, number], what: string) => have < lo ? out.push({ id: `s:${what}`, group: "Structure", text: <>Add {fmt(lo - have)} {what} <span className="dim">· {fmt(have)} now, top pages {fmt(lo)}–{fmt(hi)}</span></>, plain: `Add about ${lo - have} ${what} (now ${have}, top pages ${lo}–${hi})` }) : 0;
  add(p.words, p.wordRange, "words"); add(p.headings, p.headingRange, "headings"); add(p.images, p.imageRange, "images");
  p.missingTerms.forEach((t) => out.push({ id: `t:${t.term}`, group: "Terms to add", text: <>Use “{t.term}” {t.min}–{t.max}× <span className="dim">· {t.used} now</span></>, plain: `Use "${t.term}" ${t.min}–${t.max} times (now ${t.used})` }));
  p.linkIdeas.forEach((l) => out.push({ id: `l:${l.from}`, group: "Internal links", text: <>Link “{l.anchor}” from <b>{l.from}</b><span className="axquote">“{l.sentence}”</span></>, plain: `On ${l.from}, link "${l.anchor}": "${l.sentence}"` }));
  if (p.titleLength < 30 || p.titleLength > 60) out.push({ id: "m:title", group: "On the page", text: <>Rewrite the title tag <span className="dim">· {p.titleLength} characters, aim for 30–60</span></>, plain: `Rewrite the title tag to 30–60 characters (now ${p.titleLength})` });
  if (!p.metaLength || p.metaLength < 120 || p.metaLength > 160) out.push({ id: "m:meta", group: "On the page", text: <>{p.metaLength ? "Rewrite" : "Write"} the meta description <span className="dim">· {p.metaLength ? `${p.metaLength} characters` : "missing"}, aim for 120–160</span></>, plain: `${p.metaLength ? "Rewrite" : "Write"} the meta description, 120–160 characters` });
  out.push({ id: "m:fresh", group: "On the page", text: <>Refresh dates, facts and examples{p.updated && <span className="dim"> · last updated {p.updated}</span>}</>, plain: `Refresh dates, facts and examples${p.updated ? ` (last updated ${p.updated})` : ""}` });
  if (p.lcp > 2.5) out.push({ id: "i:lcp", group: "On the page", info: true, text: <>Load time {p.lcp.toFixed(1)}s <span className="dim">· Google wants under 2.5s; a site fix, not a content change</span></>, plain: "" });
  return out;
}

function AuditDetail({ p, live, planned, onDetail, onPlan, onEditor }: { p: SitePage; live?: boolean; planned?: { id: string }; onDetail: () => void; onPlan: (plan: { changes: string[]; notes: string }, rewrite?: boolean) => void; onEditor: (plan: { changes: string[]; notes: string }) => void }) {
  const s = useStore(); const ch = s.auditChoices?.[p.url] ?? { off: [], notes: "" };
  const all = changesFor(p); const on = all.filter((c) => !c.info && !ch.off.includes(c.id));
  const plan = { changes: on.map((c) => c.plain), notes: ch.notes };
  const groups = [...new Set(all.map((c) => c.group))];
  return (
    <div className="axd">
      <div className="axhead">
        <div style={{ minWidth: 0 }}>
          <div className="tiny dim axtitle">{p.title}</div>
          <h2>{p.url === "/" ? "Home page" : p.url}</h2>
          {p.basis && <div className="tiny dim">{p.basis}</div>}
          {!p.unscored && <div className="small dim">{p.keyword} · {live ? <span title="Impressions for this search, last 28 days">{fmt(p.volume)} impr.</span> : <>{fmt(p.volume)} SV</>} · {p.position ? `#${p.position}` : "not ranking"}</div>}
        </div>
        {!p.unscored && <div className="axscore"><Ring score={p.score} size={56} /><span className="tiny dim">top pages {p.topAvg}</span></div>}
      </div>
      {ch.skipped && <div className="axskip"><span>Skipped. It won't show in To optimize.</span><button className="btn small" onClick={() => act.setAuditChoice(p.url, { skipped: false })}>Undo</button></div>}
      {!p.unscored && <div className="axlist">
        <div className="spread"><b className="small">Changes for Claude</b><span className="tiny dim">{on.length} of {all.filter((c) => !c.info).length} on · untick what you don't want</span></div>
        {groups.map((g) => <div key={g} className="axgroup"><div className="axg">{g}</div>
          {all.filter((c) => c.group === g).map((c) => c.info
            ? <div key={c.id} className="axrow info"><span className="axbox" aria-hidden="true">i</span><span>{c.text}</span></div>
            : <label key={c.id} className={`axrow ${ch.off.includes(c.id) ? "off" : ""}`}><input type="checkbox" checked={!ch.off.includes(c.id)} onChange={() => act.setAuditChoice(p.url, { toggle: c.id })} /><span>{c.text}</span></label>)}
        </div>)}
      </div>}
      <div className="axfoot">
        <label className="col" style={{ gap: 4 }}><span className="small" style={{ fontWeight: 500 }}>Notes for Claude</span>
          <textarea aria-label="Keep the pricing table. Don't mention competitors" className="input" rows={2} placeholder="Write your notes" value={ch.notes} onChange={(e) => act.setAuditChoice(p.url, { notes: e.target.value })} /></label>
        {planned && <div className="axplanned small"><Status tone="acc">In your plan</Status><Link href={`/content/${planned.id}`}>Open it</Link></div>}
        <div className="row axbtns">
          {/* Mo, 2 Dec: already planned → the one button opens it (the old one closed the drawer and did nothing). */}
          {planned ? <Link className="btn primary" href={`/content/${planned.id}`}>Open it in your plan</Link> : <>
          {canRewrite(s, p.url) ? <button className="btn primary" disabled={!on.length || p.unscored} title="Joins your plan as a rewrite of this article with only these changes: brief, Claude's draft, your review. You confirm before it replaces the article." onClick={() => onPlan(plan)}>Optimize with Claude ({on.length})</button>
            : <button className="btn primary" disabled={p.unscored} title="A new article on the same search that links to this page. This page stays as it is." onClick={() => onPlan(plan)}>{auditVerb(s, p.url)}</button>}
          {!canRewrite(s, p.url) && <button className="btn" disabled={!on.length || p.unscored} title="Joins your plan as a rewrite of this page with only these changes. You confirm before it replaces the page." onClick={() => onPlan(plan, true)}>Rewrite this page instead</button>}
          {/* Only an article can be edited in place; a service page's button would have opened a new article's brief. */}
          {canRewrite(s, p.url) && <button className="btn" disabled={p.unscored} onClick={() => onEditor(plan)}>Open in editor</button>}
          <button className="btn" disabled={p.unscored} title="Every section of this page against the top 10 for its keyword" onClick={onDetail}>Check in detail</button></>}
          <span className="grow" />
          {!ch.skipped && <button className="btn ghost small" title="Hide it from To optimize; you can undo" onClick={() => act.setAuditChoice(p.url, { skipped: true })}>Skip page</button>}
        </div>
      </div>
    </div>
  );
}
