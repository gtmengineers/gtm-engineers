"use client";
// Competitors › Site structure: how a competitor has built its site and what to learn from it, copied from
// Ahrefs Site Explorer › Site structure for the tree. Totals with you beside them, What to learn (written by the
// customer's own AI), the sections tree, page patterns (one template, many pages) and how one page of the picked pattern
// is built. Compare shows sections down the side and you plus each competitor across.
// Demo: the approved mock's sample numbers (lib/demo.ts). Live: /api/competitors/structure.
import { Fragment, useCallback, useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { everyVisible } from "@/lib/poll";
import { act, useStore } from "@/lib/store";
import { demoStructures } from "@/lib/demo-lazy";
import { compact, compareRows, KIND, monthYear, num, pct, pctWords, planLabel, shareOf, withYou, type SFolder, type SiteStructure, type STake } from "@/lib/structure";
import { Empty, ErrorLine, Skel, SkelTable } from "./ui";
import { MetricStrip } from "./datatable";
import { Icon } from "./icons";

type Data = { period: string | null; running: boolean; mine: SiteStructure | null; sites: SiteStructure[] };
const NAMES_HINT = "Naming a competitor needs your yes";
const CREDITS_LINE = "up to $0.05 a competitor";

/** Every site's structure: demo from the sample data, live from the server (polled while a read runs). */
export function useStructures() {
  const s = useStore();
  const live = isLive();
  const [d, setD] = useState<Data | null>(null);
  const [err, setErr] = useState("");
  const [asked, setAsked] = useState<string | null>(null);
  const load = useCallback(() => fetch("/api/competitors/structure", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject(r.status))).then((j: Data) => { setD(j); setErr(""); }).catch(() => setErr("Couldn't load site structure. Try again in a moment.")), []);
  useEffect(() => { if (live) void load(); }, [live, load]);
  const running = live && (!!d?.running || !!asked);
  useEffect(() => (running ? everyVisible(() => void load(), 4000) : undefined), [running, load]);
  useEffect(() => { if (asked && d && !d.running) { const t = setTimeout(() => setAsked(null), 8000); return () => clearTimeout(t); } }, [asked, d]);
  const site = s.context?.site ?? "fernway.io";
  const doms = s.competitors.filter((c) => c.on).map((c) => c.domain).join(",") || s.competitors.map((c) => c.domain).join(",");
  const demo = useMemo<Data | null>(() => {
    if (live) return null;
    const x = demoStructures(site, doms.split(",").filter(Boolean));
    return { period: "2026-11", running: false, mine: x.mine, sites: x.sites.map((y) => withYou(y, x.mine)) };
  }, [live, site, doms]);
  const post = async (body: Record<string, unknown>) => {
    setAsked(String(body.domain ?? "all"));
    await fetch("/api/competitors/structure", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => {});
    void load();
  };
  const refresh = (domain?: string) => (live ? post(domain ? { domain } : {}) : act.notify(`Site structure read again${domain ? ` · ${domain}` : ""}`));
  const rewrite = (domain: string) => (live ? post({ domain, takeaways: true }) : undefined);
  return { data: live ? d : demo, err, refresh, rewrite, running };
}

/** Plan a section's keywords: they join the content plan (the normal plan review). */
function usePlan() {
  const s = useStore();
  const planned = useMemo(() => new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => p.keyword.toLowerCase())), [s.pages]);
  const inPlan = (ks: string[]) => ks.length > 0 && ks.every((k) => planned.has(k.toLowerCase()));
  const plan = (ks: string[]) => {
    const want = ks.map((k) => k.toLowerCase().trim()).filter(Boolean);
    for (const k of want) act.addOwn(k, { plan: false });
    const out = act.planKeywords(act.candidateIds(want));
    if (!out.length) act.notify("Already in your plan");
  };
  return { inPlan, plan };
}

function PlanButton({ label, keywords, kind, primary }: { label: string; keywords: string[]; kind?: SFolder["kind"]; primary?: boolean }) {
  const { inPlan, plan } = usePlan();
  if (!label || !keywords.length) return null;
  const done = inPlan(keywords);
  const hint = `${kind && KIND[kind].names ? `${NAMES_HINT} · ` : ""}Adds ${keywords.length} to your plan: ${keywords.join(", ")}`;
  return <button className={`btn small${primary && !done ? " primary" : ""}`} disabled={done} title={done ? "In your plan" : hint} onClick={() => plan(keywords)}>{done ? "In plan" : label}</button>;
}

const readOn = (at: string) => { const d = new Date(at); return Number.isNaN(d.getTime()) ? "" : d.toLocaleDateString("en-US", { month: "short", day: "numeric" }); };

/** The Site structure tab for one competitor. */
export function StructureTab({ domain }: { domain: string }) {
  const { data, err, refresh, rewrite, running } = useStructures();
  const x = data?.sites.find((y) => y.domain === domain.replace(/^www\./, ""));
  if (!data) return err ? <ErrorLine>{err}</ErrorLine> : <><Skel w={260} /><div style={{ height: 12 }} /><SkelTable rows={8} cols={6} /></>;
  if (!x) return <Empty icon="layers" title={running ? "Reading their site structure" : "Site structure not read yet"}
    text={running ? "Every sitemap file, then one sample page per pattern · a few minutes" : `Every sitemap file, then one sample page per pattern · ${CREDITS_LINE}`}
    action={running ? undefined : <button className="btn primary" onClick={() => void refresh(domain)}>Read site structure</button>} />;
  return <StructureView x={x} running={running} onRefresh={() => void refresh(domain)} onRewrite={() => void rewrite(domain)} />;
}

function StructureView({ x, running, onRefresh, onRewrite }: { x: SiteStructure; running: boolean; onRefresh: () => void; onRewrite: () => void }) {
  const [open, setOpen] = useState<Record<string, boolean>>(() => { const f = x.folders.find((y) => y.pattern && y.kids.length); return f ? { [f.path]: true } : {}; });
  const [sort, setSort] = useState<"traffic" | "pages">("traffic");
  const [pick, setPick] = useState(0);
  const you = x.you;
  const files = x.files.capped ? `Counted from ${num(x.files.read)} of at least ${num(x.files.total)} sitemap files` : "Every address in every sitemap file, counted";
  const takes = x.takeaways ?? [];
  // One blue button: the first takeaway still to plan.
  const { inPlan } = usePlan();
  const firstPlan = takes.findIndex((t) => !t.skip && t.kind && KIND[t.kind].plan && t.keywords?.length && !inPlan(t.keywords));
  const folders = [...x.folders].sort((a, b) => (a.path === "Other" ? 1 : b.path === "Other" ? -1 : 0) || (sort === "traffic" ? (b.traffic ?? -1) - (a.traffic ?? -1) : (b.pages ?? -1) - (a.pages ?? -1)));
  const maxShare = Math.max(1, ...x.folders.map((f) => shareOf(f.traffic, x.traffic) ?? 0));
  const sel = x.patterns[Math.min(pick, x.patterns.length - 1)];
  const youCell = (v: number | null | undefined) => (v === undefined ? "" : v === null ? <span className="dim">—</span> : v === 0 ? <span className="tag warn">None</span> : num(v));
  const shareCell = (t: number | null) => { const s = shareOf(t, x.traffic); return <div className="ssshare"><span className="bar"><i style={{ width: `${s === null ? 0 : Math.max(1, (s / maxShare) * 100)}%` }} /></span><span>{pct(s)}</span></div>; };
  return <>
    <div className="ssmeta">
      <span className="small dim" title="Pages from their sitemaps; traffic and keywords from the monthly competitor research">Read {readOn(x.at)} · refreshes monthly</span>
      <span className="grow" />
      <span className="tiny dim">{CREDITS_LINE}</span>
      <button className="btn small" disabled={running} onClick={onRefresh}>{running ? "Reading…" : "Read structure again"}</button>
    </div>

    <div className="cxstrip"><MetricStrip items={[
      { label: <span title={files}>Pages</span>, value: num(x.pages), sub: you ? `You: ${num(you.pages)}` : undefined },
      { label: "Sections", value: num(x.folders.length), sub: you ? `You: ${num(you.sections)}` : undefined },
      { label: <span title="Sections built from one page template at scale">Page patterns</span>, value: num(x.patterns.length), sub: you ? `You: ${num(you.patterns)}` : undefined },
      { label: <span title="Estimated monthly visits from search">Search traffic</span>, value: compact(x.traffic), sub: you ? `You: ${compact(you.traffic)}` : undefined },
    ]} /></div>

    <div className="card sslearn" aria-label="What to learn">
      <div className="cxhead"><h3>What to learn</h3><span className="tiny dim" title="Written by your AI from this site's structure, its search data and yours">by your AI</span></div>
      {x.takeawayStatus === "waiting_ai" && !takes.length ? <div className="ssline small"><span className="dim grow">Takeaways are written by your own Claude or ChatGPT.</span><Link className="btn small" href="/connections#claude">Connect your AI</Link><button className="btn small ghost" onClick={onRewrite}>Write takeaways</button></div>
        : x.takeawayStatus === "writing" ? <div className="ssline small dim"><span className="spin" /> Your AI is writing takeaways…</div>
        : x.takeawayStatus === "failed" && !takes.length ? <div className="ssline small"><span className="dim grow">Your AI&apos;s takeaways didn&apos;t come through.</span><button className="btn small" onClick={onRewrite}>Write takeaways</button></div>
        : !takes.length ? <div className="ssline small dim">No takeaways yet</div>
        : takes.map((t, i) => <Takeaway key={i} t={t} n={i + 1} primary={i === firstPlan} />)}
    </div>

    <div className="ssgrid">
      <div className="card sstree" aria-label="Sections">
        <div className="sshead"><h3>Sections</h3><span className="tiny dim">Open a folder for its subfolders and top pages</span><span className="grow" />
          <span className="tiny dim">Sort</span><div className="chips">{(["traffic", "pages"] as const).map((k) => <button key={k} className={sort === k ? "on" : ""} onClick={() => setSort(k)}>{k === "traffic" ? "Traffic" : "Pages"}</button>)}</div></div>
        <div className="ssscroll"><table className="dt">
          <thead><tr><th>Path</th><th className="num">Pages</th><th className="num" title="Estimated monthly visits from search">Traffic</th><th style={{ width: 150 }}>Share of traffic</th><th className="num" title="Keywords among their top 400 that land here">KWs</th><th className="num" title="Pages you have in the same kind of section">You</th></tr></thead>
          <tbody>{folders.map((f) => { const on = !!open[f.path]; return <Fragment key={f.path}>
            <tr>
              <td><div className="sspath">
                {f.kids.length ? <button className="sscaret" aria-label={`${on ? "Close" : "Open"} ${f.path}`} aria-expanded={on} onClick={() => setOpen({ ...open, [f.path]: !on })}><Icon name="chevron" size={12} /></button> : <span className="sscaret-sp" />}
                <span className="ssmono" title={KIND[f.kind].name}>{f.path === "/" ? "/ (home page)" : f.path}</span>
                {f.pattern && <span className="tag acc" title="Built from one page template">pattern</span>}
              </div></td>
              <td className="num">{num(f.pages)}</td><td className="num"><b>{num(f.traffic)}</b></td><td>{shareCell(f.traffic)}</td><td className="num">{num(f.kw)}</td><td className="num">{youCell(f.you)}</td>
            </tr>
            {on && f.kids.map((k) => <tr key={k.path} className="sskid">
              <td><div className="sspath"><span className="sscaret-sp" /><span className="sscaret-sp" /><span className={k.more ? "dim" : "ssmono"}>{k.path}</span></div></td>
              <td className="num">{k.more ? "" : num(k.pages)}</td><td className="num">{num(k.more && !k.traffic ? null : k.traffic)}</td><td>{shareCell(k.more && !k.traffic ? null : k.traffic)}</td><td className="num">{k.more ? "" : num(k.kw)}</td><td className="num">{k.more ? "" : youCell(k.you)}</td>
            </tr>)}
          </Fragment>; })}</tbody>
        </table></div>
      </div>

      <div className="sspats" aria-label="Page patterns">
        <div className="sshead flat"><h3>Page patterns</h3><span className="tiny dim" title="Many pages that share one address shape and one template">One template, many pages</span></div>
        {x.patterns.length ? x.patterns.map((p, i) => <button key={p.shape} className={`sspat${sel === p ? " on" : ""}`} aria-pressed={sel === p} onClick={() => setPick(i)}>
          <span className="sspat-top"><span className="ssmono"><b>{p.shape}</b></span><span className="grow" /><span className="tiny dim" title="Earliest date in their sitemap for these pages">since {monthYear(p.since)}</span></span>
          <span className="sspat-sub"><span><b>{num(p.pages)}</b> pages</span><span><b>{pctWords(shareOf(p.traffic, x.traffic))}</b> of traffic</span><span>You: {p.you === undefined ? "—" : num(p.you)}</span></span>
        </button>) : <div className="card small dim" style={{ padding: 16 }}>No patterns: no section has 20+ pages from one template</div>}
      </div>
    </div>

    {sel && <div className="card ssbuilt" aria-label="How a page is built">
      <div className="sshead flat"><h3>How a page is built</h3><span className="ssmono dim">{sel.shape}</span><span className="grow" />
        {sel.outline && (() => { const path = sel.outline.url.replace(/^https?:\/\/[^/]+/, "") || "/"; return <span className="tiny dim">Sample: <a className="ssmono" href={`https://${x.domain}${path}`} target="_blank" rel="noreferrer">{path}</a></span>; })()}</div>
      {!sel.outline ? <div className="ssline small" style={{ borderTop: 0, padding: 0 }}><span className="dim grow">No sample page read for this pattern yet{sel.sample ? ` · ${sel.sample}` : ""}</span><PlanButton label={planLabel(sel.kind)} keywords={sel.keywords} kind={sel.kind} primary={firstPlan < 0} /></div> : <div className="ssbuilt-grid">
        <div className="ssoutline">
          <div className="ssoutline-h tiny dim">Outline, top to bottom</div>
          {sel.outline.blocks.map((b, i) => <div key={i} className="ssblock"><span className="tag mute">{b.tag}</span><span className="grow">{b.text}</span><span className="tiny dim">{b.note}</span></div>)}
        </div>
        <div className="ssfacts">
          <div className="ssnums"><div><span className="tiny dim">Words</span><b>~{num(sel.outline.words)}</b></div><div><span className="tiny dim" title="Links to other pages on their site">Internal links</span><b>{num(sel.outline.links)}</b></div></div>
          <div><div className="tiny dim">Schema</div><div className="sschips">{sel.outline.schema.length ? sel.outline.schema.map((s) => <span key={s} className="tag mute">{s}</span>) : <span className="small dim">None found</span>}</div></div>
          <div><div className="tiny dim">Links to</div><div className="small">{sel.outline.linksTo ? sel.outline.linksTo.replace(/^./, (c) => c.toUpperCase()) : "—"}</div></div>
          <div><div className="tiny dim">Call to action</div><div className="small">{sel.outline.cta || "—"}</div></div>
          <div><PlanButton label={planLabel(sel.kind)} keywords={sel.keywords} kind={sel.kind} primary={firstPlan < 0} /></div>
        </div>
      </div>}
    </div>}
    <div className="tiny dim" style={{ marginTop: 12 }}>Pages counted from every sitemap file · traffic and keywords from their top 400 keywords in the monthly competitor research</div>
  </>;
}

function Takeaway({ t, n, primary }: { t: STake; n: number; primary: boolean }) {
  return <div className="sstake">
    <span className="ssnum">{n}</span>
    <span className="grow small">{t.text}</span>
    {t.skip ? <span className="tag mute" title="Many pages, little search traffic">Not worth copying</span>
      : t.kind && KIND[t.kind].plan ? <PlanButton label={planLabel(t.kind)} keywords={t.keywords ?? []} kind={t.kind} primary={primary} /> : null}
  </div>;
}

/** Compare › Site structure: sections down the side; you and each competitor across. */
export function StructureCompare({ domains }: { domains?: string[] }) {
  const { data, err } = useStructures();
  const s = useStore();
  const { inPlan } = usePlan();
  if (!data) return err ? <ErrorLine>{err}</ErrorLine> : <SkelTable rows={7} cols={5} />;
  const sites = domains ? domains.map((d) => data.sites.find((y) => y.domain === d)).filter((y): y is SiteStructure => !!y) : data.sites.slice(0, 4);
  if (!sites.length) return <Empty icon="layers" title="No site structure yet" text="It's read once a month with the competitor research" action={<Link className="btn small" href="/competitors">Open Competitors</Link>} />;
  const rows = compareRows(data.mine, sites);
  const firstPlan = rows.findIndex((r) => r.plan && r.keywords.length && !inPlan(r.keywords));
  const site = data.mine?.domain ?? s.context?.site ?? "";
  const cell = (c: { pages: number; share: number | null } | null, you: boolean, missing: boolean) => !c
    ? <span className={`tag ${you && missing ? "warn" : "mute"}`} title={you && missing ? "Two or more competitors get real traffic from a section you don't have" : undefined}>{you && missing ? "Missing" : "None"}</span>
    : <div className="sscell"><span><b>{num(c.pages)}</b> pages · {pctWords(c.share)}</span><span className={`bar${you ? " you" : ""}`}><i style={{ width: `${Math.max(2, Math.min(100, (c.share ?? 0) * 1.4))}%` }} /></span></div>;
  return <div className="tcard"><table className="dt sscompare">
    <thead><tr><th>Section</th><th className="ssyou"><span className="ssyou-l">You</span> · {site}</th>{sites.map((y) => <th key={y.domain}><Link href={`/competitors/${y.domain}?tab=structure`}>{y.domain}</Link></th>)}<th /></tr></thead>
    <tbody>
      {rows.map((r, i) => <tr key={r.kind}>
        <td><div className="ssname"><b>{r.name}</b><span className="ssmono tiny dim">{r.shape}</span></div></td>
        {r.cells.map((c, k) => <td key={k} className={k === 0 ? "ssyou" : undefined}>{cell(c, k === 0, r.missing)}</td>)}
        <td style={{ textAlign: "right" }}>{r.plan && <PlanButton label={r.plan} keywords={r.keywords} kind={r.kind} primary={i === firstPlan} />}</td>
      </tr>)}
      <tr className="sstotal"><td><b>All pages</b></td><td className="ssyou"><b>{num(data.mine?.pages ?? null)}</b></td>{sites.map((y) => <td key={y.domain}><b>{num(y.pages)}</b></td>)}<td /></tr>
    </tbody>
  </table></div>;
}
