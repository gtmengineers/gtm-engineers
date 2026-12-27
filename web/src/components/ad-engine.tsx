"use client";
// The new Make an ad.
// 1 Start from a website · 2 What we found · 3 Ideas to approve · 4 Pictures (approve, edit a part, remix) ·
// 5 Approved: the recipe, where it runs, make more like it, upload to Meta paused.
import Link from "next/link";
import { useCallback, useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { Icon } from "@/components/icons";
import { ErrorLine, Section, Status } from "@/components/ui";
import { Favicon } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import { Drawer } from "@/components/shell";
import { useStore } from "@/lib/store";
import { useAI } from "@/lib/ai-connections";
import { adaptivePoll } from "@/lib/poll";
import { useCredits } from "@/components/credits";
import { cents, money } from "@/lib/money";

/** The usual cost of an action in dollars (the price list), or the measured cost when prices haven't loaded. */
function usePrice() { const me = useCredits(); return (k: string, n: number, usd: number) => { const c = me?.prices?.[k]; return c !== undefined ? cents(c * n) : money(usd * n); }; }

type Research = { id: string; url: string; brand_name: string | null; competitors: string[]; status: string; created_at: string; own: boolean | null; ideas: number; approved: number; findings: number; picture?: string | null };
type Idea = { id: string; headline: string; sub: string | null; cta: string | null; picture_idea: string; hook: string | null; answers: string | null; gap: string | null; status: string };
type Finding = { kind: "pain" | "outcome" | "objection"; text: string; quote: string | null; source_url: string | null; source: string | null };
type Creative = { id: string; concept_id: string | null; parent_id: string | null; change: string | null; size: string; asset_key: string | null; status: string; error: string | null; checks: any; view: string | null; created_at: string; request?: any };

export const SIZE_LABEL: Record<string, string> = { "meta-4x5": "Meta 4:5 feed", "meta-9x16": "Meta 9:16 Stories", "meta-1x1": "Meta 1:1", "li-1x1": "LinkedIn square", "li-4x5": "LinkedIn tall", "li-1.91": "LinkedIn wide" };
const RATIO: Record<string, string> = { "meta-4x5": "4/5", "meta-9x16": "9/16", "meta-1x1": "1/1", "li-1x1": "1/1", "li-4x5": "4/5", "li-1.91": "1.91/1" };
const KIND: Record<string, [string, string]> = { pain: ["Pain", "bad"], outcome: ["Outcome", "good"], objection: ["Objection", "warn"] };

async function api(body: object) {
  const r = await fetch("/api/ads/engine", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {};
  if (!r?.ok) throw new Error(j.error ?? "Couldn't do that · try again");
  return j;
}
const ago = (iso: string) => { const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" }); };
const host = (u: string) => u.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
const nameOf = (domain: string) => { const b = domain.replace(/^www\./, "").split(".")[0] ?? domain; return b.charAt(0).toUpperCase() + b.slice(1); };

// ---- 1 · Start from a website ----------------------------------------------------------------------------------------
export function AdStart({ wordsHref }: { wordsHref: string }) {
  const s = useStore(); const router = useRouter(); const price = usePrice();
  const [url, setUrl] = useState(s.context?.site ?? "");
  const [rivals, setRivals] = useState<string[]>(() => (s.competitors ?? []).filter((c) => c.on && !c.mine).slice(0, 3).map((c) => nameOf(c.domain)));
  const [adding, setAdding] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [past, setPast] = useState<Research[] | null>(null);
  useEffect(() => { fetch("/api/ads/engine?view=list", { cache: "no-store" }).then((r) => r.json()).then((j) => setPast(j.research ?? [])).catch(() => setPast([])); }, []);
  const go = async () => {
    if (!url.trim()) { setErr("Enter a website"); return; }
    setBusy(true); setErr("");
    try { const j = await api({ action: "research", url, competitors: rivals }); router.push(`/creatives/ads/research/${j.id}`); }
    catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  return (
    <div className="col" style={{ gap: 28 }}>
      <div className="card col" style={{ gap: 12, maxWidth: 760 }}>
        <label className="col" style={{ gap: 4 }}><span className="tiny dim" title="Any site works: a client's or a new product's ads use that site's own name and colors">Website</span>
          <input className="input" value={url} onChange={(e) => { setUrl(e.target.value); setErr(""); }} placeholder="yourcompany.com" onKeyDown={(e) => { if (e.key === "Enter") void go(); }} /></label>
        <div className="col" style={{ gap: 6 }}><span className="tiny dim" title="We read their live Meta and LinkedIn ads, so ideas go where they don't">Compare with</span>
          <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
            {rivals.map((r) => <span key={r} className="tag mute" style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>{r}<button className="linkbtn tiny" aria-label={`Remove ${r}`} onClick={() => setRivals(rivals.filter((x) => x !== r))}><Icon name="x" size={11} /></button></span>)}
            {rivals.length < 3 && <form className="row" style={{ gap: 4 }} onSubmit={(e) => { e.preventDefault(); const v = adding.trim(); if (v && !rivals.includes(v)) setRivals([...rivals, v]); setAdding(""); }}>
              <input className="input" style={{ width: 150, padding: "2px 8px" }} placeholder="+ Add a competitor" value={adding} onChange={(e) => setAdding(e.target.value)} aria-label="Add a competitor" /></form>}
          </div></div>
        {err && <ErrorLine>{err}</ErrorLine>}
        <div className="row" style={{ justifyContent: "space-between" }}>
          <button className="btn primary" disabled={busy} onClick={go}>{busy ? <><span className="spin" />Researching · about 20 seconds</> : <><Icon name="search" size={14} />Research this site</>}</button>
          <span className="tiny dim" title="Reads the site, buyers on Reddit, and the live Meta and LinkedIn ads of the brand and its competitors">about {price("creatives.ad_research", 1, 0.02)}</span>
        </div>
      </div>
      {past !== null && past.length > 0 && <Section title={<>Your research <span className="dim" style={{ fontWeight: 400 }}>{past.length}</span></>}>
        <div className="cgrid">{past.map((r) => {
          const [label, tone] = r.status === "failed" ? ["Failed", "bad"] : r.status === "gathering" ? ["Gathering", "mute"] : r.ideas ? [`${r.approved} of ${r.ideas} ideas approved`, r.approved ? "good" : "warn"] : ["Findings to write", "warn"];
          return (
            <Link key={r.id} href={`/creatives/ads/research/${r.id}`} className="ccard" style={{ textDecoration: "none", color: "inherit" }}>
              <span className="tileart" style={{ aspectRatio: "16 / 10" }}>
                {r.picture ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={r.picture} alt="" style={{ width: "100%", height: "100%", objectFit: "cover" }} onError={(e) => { e.currentTarget.style.display = "none"; }} /> : <Favicon domain={host(r.url)} size={40} />}
              </span>
              <span className="row" style={{ gap: 6, minWidth: 0 }}><Favicon domain={host(r.url)} size={16} /><b className="small" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{r.brand_name || host(r.url)}</b></span>
              <span className="tiny dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{r.competitors.length ? `vs ${r.competitors.join(", ")}` : "No competitors"} · {ago(r.created_at)}</span>
              <span><Status tone={tone as "good"}>{label}</Status></span>
            </Link>); })}
        </div>
      </Section>}
      <div className="row" style={{ gap: 8 }}><span className="tiny dim">Have the words already?</span><Link className="btn ghost small" href={wordsHref}>Make one from my own words</Link></div>
    </div>
  );
}

// ---- 2-4 · What we found, ideas, pictures ----------------------------------------------------------------------------
export function ResearchView({ id }: { id: string }) {
  const ai = useAI(); const writerOn = !!ai.view?.writer;
  const [r, setR] = useState<any>(null); const [pics, setPics] = useState<Creative[]>([]); const price = usePrice();
  const [err, setErr] = useState(""); const [busy, setBusy] = useState<string>("");
  const [sizes, setSizes] = useState<string[]>(["meta-4x5"]); const [versions, setVersions] = useState(1);
  const [editing, setEditing] = useState<Creative | null>(null);
  const load = useCallback(async () => {
    const [a, b] = await Promise.all([
      fetch(`/api/ads/engine?view=research&id=${id}`, { cache: "no-store" }).then((x) => x.json()),
      fetch(`/api/ads/engine?view=creatives&research=${id}`, { cache: "no-store" }).then((x) => x.json()),
    ]);
    if (a.error) setErr(a.error); else setR(a);
    const list = (b.creatives ?? []) as Creative[]; setPics(list);
    return list.map((c) => c.status).join(",") + (a.ideas?.length ?? 0);
  }, [id]);
  const making = pics.some((c) => c.status === "making");
  const poll = useRef<ReturnType<typeof adaptivePoll> | null>(null);
  useEffect(() => { void load(); poll.current = adaptivePoll(load, { fast: 3000, slow: 30_000, busy: () => making }); return () => poll.current?.stop(); }, [load]); // eslint-disable-line react-hooks/exhaustive-deps
  const run = async (key: string, body: object) => { setBusy(key); setErr(""); try { await api(body); await load(); poll.current?.kick(); } catch (e) { setErr((e as Error).message); } setBusy(""); };

  if (!r) return err ? <ErrorLine>{err}</ErrorLine> : <span className="tiny dim row" style={{ gap: 8 }}><span className="spin" />Loading…</span>;
  const ev = r.evidence ?? {}; const ideas = (r.ideas ?? []) as Idea[]; const findings = (r.findings ?? []) as Finding[];
  const approved = ideas.filter((i) => i.status === "approved");
  const quotes = findings.filter((f) => f.quote).slice(0, 4);
  const rivalAds = ((ev.ads?.competitors ?? []) as any[]).flatMap((c) => (c.ads ?? []).slice(0, 2)).slice(0, 4);
  const sg = r.styleGuide;
  return (
    <div className="col" style={{ gap: 22 }}>
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="tiny dim">{ev.brand?.own === false ? `${ev.brand?.name}'s own brand · ` : ""}{(ev.reddit ?? []).length} buyer post{(ev.reddit ?? []).length === 1 ? "" : "s"} · {(ev.ads?.brand ?? []).length + rivalAds.length} live ad{(ev.ads?.brand ?? []).length + rivalAds.length === 1 ? "" : "s"} · gathered {ago(r.created_at)}{r.cost_usd === 0 ? " · samples (live data isn't connected)" : ""}</div>

      <div style={{ display: "grid", gridTemplateColumns: "minmax(0,1fr) minmax(0,1fr)", gap: 18 }}>
        <div className="col" style={{ gap: 10, minWidth: 0 }}>
          <span className="tiny dim" title="Copied word for word; a quote that isn't in the research is dropped">Buyers&apos; own words</span>
          {(quotes.length ? quotes.map((f) => ({ q: f.quote!, url: f.source_url, src: f.source })) : (ev.reddit ?? []).slice(0, 3).map((p: any) => ({ q: p.title, url: p.url, src: `r/${p.subreddit}` }))).map((x: any, i: number) => (
            <div key={i} className="card row" style={{ gap: 10, alignItems: "flex-start", padding: "10px 12px" }}>
              <ToolLogo name="Reddit" size={18} />
              <span className="small" style={{ minWidth: 0 }}>“{x.q}”{x.url && <><br /><a className="tiny dim" href={x.url} target="_blank" rel="noopener noreferrer">{x.src ?? "source"} ↗</a></>}</span>
            </div>))}
          <span className="tiny dim" style={{ marginTop: 6 }} title="What they run now, so ideas go where they don't">Competitors&apos; live ads</span>
          {rivalAds.length ? <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(150px,1fr))", gap: 10 }}>{rivalAds.map((a: any, i: number) => (
            <a key={i} className="ccard" href={a.url ?? undefined} target="_blank" rel="noopener noreferrer" style={{ textDecoration: "none", color: "inherit" }}>
              <span className="tileart" style={{ aspectRatio: "1 / 1" }}>{a.picture ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={a.picture} alt="" style={{ width: "100%", height: "100%", objectFit: "cover" }} /> : <ToolLogo name={a.platform === "meta" ? "Meta Ads" : "LinkedIn"} size={28} />}</span>
              <span className="row" style={{ gap: 6, minWidth: 0 }}><ToolLogo name={a.platform === "meta" ? "Meta Ads" : "LinkedIn"} size={14} /><b className="tiny" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{a.advertiser}</b></span>
              <span className="tiny dim" style={{ display: "-webkit-box", WebkitLineClamp: 2, WebkitBoxOrient: "vertical", overflow: "hidden" }}>{a.headline || a.body?.slice(0, 90)}</span>
            </a>))}</div> : <span className="tiny dim">No live competitor ads found</span>}
        </div>
        <div className="col" style={{ gap: 10, minWidth: 0 }}>
          <span className="tiny dim" title="Written by your own AI (Claude or ChatGPT), never ours">What your AI found</span>
          {findings.length ? <div className="card col" style={{ gap: 6 }}>{findings.slice(0, 9).map((f, i) => (
            <div key={i} className="small"><span className={`tag ${KIND[f.kind]?.[1]}`}>{KIND[f.kind]?.[0]}</span> {f.text}{f.quote && <span className="tiny dim"> · with quote</span>}</div>))}</div>
            : !writerOn && !ai.view ? null
            : !writerOn ? <div className="nudge"><span className="ai">✦</span><div className="spread" style={{ gap: 12 }}><span className="small">The findings and ideas are written by your own AI (Claude or ChatGPT), which isn&apos;t connected yet. Nothing is written until it is.</span><Link className="btn small" href="/settings/your-ai">Connect your AI</Link></div></div>
            : <div className="card col" style={{ gap: 8 }}><span className="small">Your AI reads all of this and writes the pains, outcomes, objections, a style guide and ideas.</span>
                <span><button className="btn primary small" disabled={!!busy} onClick={() => run("distill", { action: "distill", id, ideas: 5 })}>{busy === "distill" ? <><span className="spin" />Your AI is writing · about a minute</> : <><Icon name="sparkles" size={13} />Write 5 ideas with my AI</>}</button></span></div>}
          {sg && <>
            <span className="tiny dim">Style guide <span className="dim">· v{sg.version}</span></span>
            <div className="card col" style={{ gap: 6 }}>
              <div className="row" style={{ gap: 6 }}>{(sg.colors ?? []).map((c: string) => <span key={c} title={c} style={{ width: 24, height: 24, borderRadius: 6, background: c, border: "1px solid var(--n200, #e4e4e8)" }} />)}<span className="tiny dim">{[sg.fonts?.head, sg.fonts?.body].filter(Boolean).join(" / ")}</span></div>
              {(sg.imagery || sg.voice) && <span className="small">{[sg.imagery && `Imagery: ${sg.imagery}`, sg.voice && `Voice: ${sg.voice}`].filter(Boolean).join(" · ")}</span>}
              {(sg.do?.length || sg.dont?.length) ? <span className="small">{sg.do?.length ? <><span className="tag good">Do</span> {sg.do.join(", ")} </> : null}{sg.dont?.length ? <><span className="tag bad">Don&apos;t</span> {sg.dont.join(", ")}</> : null}</span> : null}
            </div></>}
        </div>
      </div>

      {ideas.length > 0 && <Section title={`${ideas.length} ideas`} action={<span className="tiny dim">Pick the ones to turn into pictures</span>}>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(240px,1fr))", gap: 12 }}>
          {ideas.map((i) => (
            <div key={i.id} className="card col" style={{ gap: 6, borderColor: i.status === "approved" ? "var(--acc, #3d4ee6)" : undefined, opacity: i.status === "skipped" ? 0.55 : 1 }}>
              <div className="row" style={{ justifyContent: "space-between" }}>{i.hook ? <span className="tag acc">{i.hook}</span> : <span />}{i.status !== "proposed" && <span className={`tag ${i.status === "skipped" ? "mute" : "good"}`}>{i.status === "approved" ? "Approved" : i.status === "made" ? "Made" : "Skipped"}</span>}</div>
              <b>{i.headline}</b>
              {(i.sub || i.cta) && <span className="small dim">{i.sub}{i.cta && <> · <b>{i.cta}</b></>}</span>}
              <span className="small">Picture: {i.picture_idea}</span>
              {i.answers && <span className="tiny dim" title="The buyers' words it answers">Answers: “{i.answers}”</span>}
              {i.gap && <span className="tiny dim" title="What competitors' ads don't say">Gap: {i.gap}</span>}
              {i.status !== "made" && <span className="row" style={{ gap: 6 }}>
                {i.status !== "approved" && <button className="btn small primary" disabled={!!busy} onClick={() => run(`a${i.id}`, { action: "decide", ids: [i.id], approve: true })}>Approve</button>}
                {i.status !== "skipped" && <button className="btn small" disabled={!!busy} onClick={() => run(`s${i.id}`, { action: "decide", ids: [i.id], approve: false })}>Skip</button>}
              </span>}
            </div>))}
        </div>
        {approved.length > 0 && (
          <div className="row" style={{ gap: 10, flexWrap: "wrap", marginTop: 14, padding: "10px 12px", borderRadius: 10, border: "1px solid var(--acc-line, #d5d9fb)", background: "var(--acc-bg, #eff1fe)" }}>
            <b>Make {approved.length} {approved.length === 1 ? "idea" : "ideas"}</b>
            {Object.keys(SIZE_LABEL).map((s) => <label key={s} className="tiny row" style={{ gap: 4 }}><input type="checkbox" checked={sizes.includes(s)} onChange={(e) => setSizes(e.target.checked ? [...sizes, s] : sizes.filter((x) => x !== s))} />{SIZE_LABEL[s]}</label>)}
            <select className="input" style={{ width: "auto", padding: "2px 6px" }} value={versions} onChange={(e) => setVersions(Number(e.target.value))} aria-label="Versions">{[1, 2, 3, 4].map((k) => <option key={k} value={k}>{k} {k === 1 ? "version" : "versions"}</option>)}</select>
            <span className="tiny dim">about {price("creatives.ad_image", approved.length * Math.max(1, sizes.length) * versions, 0.01)}</span>
            <span style={{ flex: 1 }} />
            <button className="btn primary" disabled={!!busy || !sizes.length} onClick={() => run("make", { action: "make", ids: approved.map((i) => i.id), sizes, versions })}><Icon name="wand" size={14} />{busy === "make" ? "Starting…" : "Make pictures"}</button>
          </div>)}
      </Section>}

      {pics.length > 0 && <Section title={`${pics.length} pictures`} action={<span className="tiny dim">Approve the ones ready for ads</span>}>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill,minmax(190px,1fr))", gap: 12 }}>
          {pics.map((c) => <PicCard key={c.id} c={c} busy={!!busy} onApprove={() => run(`ap${c.id}`, { action: "status", id: c.id, status: "approved" })} onEdit={() => setEditing(c)} />)}
        </div>
        {editing && <EditPanel c={editing} onClose={() => setEditing(null)} onDone={async () => { setEditing(null); await load(); poll.current?.kick(); }} />}
      </Section>}
    </div>
  );
}

function PicCard({ c, busy, onApprove, onEdit }: { c: Creative; busy: boolean; onApprove: () => void; onEdit: () => void }) {
  const spell = c.checks?.spelling;
  return (
    <div className="card col" style={{ padding: 0, overflow: "hidden", gap: 0 }}>
      <div style={{ aspectRatio: RATIO[c.size] ?? "1/1", background: "var(--n100, #f1f1f3)", display: "grid", placeItems: "center" }} className={c.status === "making" ? "shimmer" : undefined}>
        {c.view ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={c.view} alt={c.change ?? "Ad picture"} style={{ width: "100%", height: "100%", objectFit: "cover" }} />
          : c.status === "failed" ? <span className="tiny dim">Didn&apos;t make it</span> : null}
      </div>
      <div className="col" style={{ padding: "8px 10px", gap: 6 }}>
        <span className="row" style={{ gap: 6, flexWrap: "wrap" }}>
          {c.status === "making" ? <span className="tiny dim">Making · about a minute</span>
            : c.status === "failed" ? <span className="tag bad" title={c.error ?? undefined}>{/credit|wallet/i.test(c.error ?? "") ? "Not enough in your wallet · refunded" : c.error ?? "Failed · refunded"}</span>
            : spell?.ok === true ? <span className="tag good">Spelling ✓</span>
            : spell?.ok === false ? <span className="tag warn">Check the word “{spell.misspelled?.[0]?.found}”</span>
            : <span className="tag mute" title={spell?.note}>Not checked</span>}
          <span className="tiny dim">{SIZE_LABEL[c.size] ?? c.size}</span>
          {c.status === "approved" && <span className="tag good">Approved</span>}
        </span>
        {c.change && <span className="tiny dim">{c.change}</span>}
        {(c.status === "made" || c.status === "approved") && <span className="row" style={{ gap: 6 }}>
          {c.status === "made" && <button className="btn small primary" disabled={busy} onClick={onApprove}>Approve</button>}
          <button className="btn small" disabled={busy} onClick={onEdit}>Edit a part</button>
        </span>}
      </div>
    </div>
  );
}

/** Edit a part (draw a box, say the change) or remix (one change, any size). Both make a new picture; the old one stays. */
function EditPanel({ c, onClose, onDone }: { c: Creative; onClose: () => void; onDone: () => void }) {
  const [box, setBox] = useState<{ x: number; y: number; w: number; h: number } | null>(null); const price = usePrice();
  const [start, setStart] = useState<{ x: number; y: number } | null>(null);
  const [change, setChange] = useState(""); const [remix, setRemix] = useState(""); const [size, setSize] = useState(c.size);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const pt = (e: React.PointerEvent<HTMLDivElement>) => { const r = e.currentTarget.getBoundingClientRect(); return { x: Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)), y: Math.max(0, Math.min(1, (e.clientY - r.top) / r.height)) }; };
  const send = async (body: object) => { setBusy(true); setErr(""); try { await api(body); onDone(); } catch (e) { setErr((e as Error).message); setBusy(false); } };
  return (
    <div className="card" style={{ marginTop: 14, display: "grid", gridTemplateColumns: "minmax(0,300px) minmax(0,1fr)", gap: 16, alignItems: "start" }}>
      <div style={{ position: "relative", aspectRatio: RATIO[c.size] ?? "1/1", cursor: "crosshair", touchAction: "none", userSelect: "none" }}
        onPointerDown={(e) => { const p = pt(e); setStart(p); setBox({ x: p.x, y: p.y, w: 0, h: 0 }); e.currentTarget.setPointerCapture(e.pointerId); }}
        onPointerMove={(e) => { if (!start) return; const p = pt(e); setBox({ x: Math.min(start.x, p.x), y: Math.min(start.y, p.y), w: Math.abs(p.x - start.x), h: Math.abs(p.y - start.y) }); }}
        onPointerUp={() => setStart(null)} aria-label="Draw a box around the part to change">
        {c.view && /* eslint-disable-next-line @next/next/no-img-element */ <img src={c.view} alt="" draggable={false} style={{ width: "100%", height: "100%", objectFit: "cover", borderRadius: 8 }} />}
        {box && box.w > 0.01 && <span style={{ position: "absolute", left: `${box.x * 100}%`, top: `${box.y * 100}%`, width: `${box.w * 100}%`, height: `${box.h * 100}%`, border: "2.5px dashed var(--acc, #3d4ee6)", borderRadius: 4, pointerEvents: "none" }} />}
      </div>
      <div className="col" style={{ gap: 10 }}>
        <span className="row" style={{ justifyContent: "space-between" }}><b>Edit a part</b><button className="btn ghost small" onClick={onClose} aria-label="Close"><Icon name="x" size={13} /></button></span>
        <span className="tiny dim">Draw a box on the picture. Only that part changes; everything else stays.</span>
        <label className="col" style={{ gap: 4 }}><span className="tiny dim">What should change?</span>
          <input className="input" value={change} onChange={(e) => setChange(e.target.value)} placeholder="e.g. spell it “Receive your plan”" /></label>
        <span className="row" style={{ gap: 8 }}><button className="btn primary" disabled={busy || !change.trim()} onClick={() => send({ action: "edit", id: c.id, instruction: change, box: box && box.w > 0.01 ? box : undefined })}>Change this part</button><span className="tiny dim">{price("creatives.ad_image", 1, 0.01)} · the old one stays{!box || box.w <= 0.01 ? " · no box: the whole picture" : ""}</span></span>
        <hr style={{ border: 0, borderTop: "1px solid var(--n150, rgba(127,127,127,.15))", width: "100%" }} />
        <label className="col" style={{ gap: 4 }}><span className="tiny dim" title="The same recipe with one change">Or remix: one change</span>
          <input className="input" value={remix} onChange={(e) => setRemix(e.target.value)} placeholder="e.g. a person at a desk instead of the plug" /></label>
        <span className="row" style={{ gap: 8 }}><button className="btn" disabled={busy || !remix.trim()} onClick={() => send({ action: "remix", id: c.id, change: remix, size })}>Remix</button>
          <select className="input" style={{ width: "auto", padding: "2px 6px" }} value={size} onChange={(e) => setSize(e.target.value)} aria-label="Size">{Object.entries(SIZE_LABEL).map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select></span>
        {err && <ErrorLine>{err}</ErrorLine>}
      </div>
    </div>
  );
}

// ---- 5 · Approved: the recipe, where it runs, more like it, upload to Meta ------------------------------------------
export function EngineApproved({ onCount }: { onCount?: (n: number) => void } = {}) {
  const [list, setList] = useState<Creative[] | null>(null); const [open, setOpen] = useState<string | null>(null);
  const load = useCallback(() => fetch("/api/ads/engine?view=creatives&status=approved", { cache: "no-store" }).then((r) => r.json()).then((j) => { const l = j.creatives ?? []; setList(l); onCount?.(l.length); }).catch(() => setList([])), []); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { void load(); }, [load]);
  if (!list || !list.length) return null;
  return (
    <Section title={<>Made from your website <span className="dim" style={{ fontWeight: 400 }}>{list.length}</span></>} action={<span className="tiny dim" title="Each keeps the exact recipe it was made with, and where it runs">Open one for its recipe</span>}>
      <div className="cgrid">
        {list.map((c) => (
          <div key={c.id} className="col" style={{ gap: 8, minWidth: 0 }}>
            <button className="ccard" style={{ padding: 0, textAlign: "left" }} onClick={() => setOpen(c.id)} aria-label={`Open ${SIZE_LABEL[c.size] ?? c.size}`}>
              <span className="tileart" style={{ aspectRatio: RATIO[c.size] ?? "1/1" }}>{c.view && /* eslint-disable-next-line @next/next/no-img-element */ <img src={c.view} alt="" style={{ width: "100%", height: "100%", objectFit: "cover" }} />}</span>
            </button>
            <span className="tiny dim">{SIZE_LABEL[c.size] ?? c.size}{(c as any).placements?.length ? " · on Meta" : ""}</span>
          </div>))}
      </div>
      {open && <Drawer onClose={() => setOpen(null)}>
        <div className="spread"><b>Recipe</b><button className="btn ghost small" aria-label="Close" onClick={() => setOpen(null)}><Icon name="x" size={14} /></button></div>
        <Recipe id={open} onChanged={load} />
      </Drawer>}
    </Section>
  );
}

function Recipe({ id, onChanged }: { id: string; onChanged: () => void }) {
  const price = usePrice();
  const [d, setD] = useState<any>(null); const [meta, setMeta] = useState<any>(null); const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null); const [busy, setBusy] = useState(false);
  const [adSet, setAdSet] = useState(""); const [cta, setCta] = useState("LEARN_MORE"); const [text, setText] = useState(""); const [link, setLink] = useState("");
  const load = useCallback(async () => {
    const [a, b] = await Promise.all([fetch(`/api/ads/engine?view=creative&id=${id}`, { cache: "no-store" }).then((r) => r.json()), fetch("/api/ads/engine?view=meta", { cache: "no-store" }).then((r) => r.json()).catch(() => ({}))]);
    setD(a); setMeta(b);
    if (!text && a.idea) setText([a.idea.headline, a.idea.sub].filter(Boolean).join(". ")); if (b.adSets?.[0] && !adSet) setAdSet(b.adSets[0].id);
  }, [id]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { void load(); }, [load]);
  const send = async (body: object, done: string) => { setBusy(true); setMsg(null); try { await api(body); setMsg({ text: done }); onChanged(); await load(); } catch (e) { setMsg({ bad: true, text: (e as Error).message }); } setBusy(false); };
  if (!d?.creative) return null;
  const c = d.creative; const idea = d.idea; const placements = (c.placements ?? []) as any[];
  const metaOk = meta?.meta?.connected && meta.meta.status === "ok";
  return (
    <div className="col" style={{ gap: 14 }}>
      {c.view && /* eslint-disable-next-line @next/next/no-img-element */ <img src={c.view} alt={idea?.headline ?? "Ad"} style={{ width: "100%", maxWidth: 360, borderRadius: 8, alignSelf: "center" }} />}
      <div className="col" style={{ gap: 12, minWidth: 0 }}>
        <div className="card col" style={{ gap: 6 }}><span className="tiny dim">Recipe</span>
          {idea ? <span className="small">Idea: <b>{idea.headline}</b>{idea.hook && <span className="tiny dim"> · {idea.hook}</span>}{idea.answers && <span className="tiny dim"> · answers “{idea.answers}”</span>}</span> : <span className="small">Made from your own words</span>}
          {idea?.picture_idea && <span className="small">Picture: {idea.picture_idea}</span>}
          {d.parent && <span className="small">Made from: an earlier version · <span className="tiny dim">{c.change}</span></span>}
          {d.children > 0 && <span className="tiny dim">{d.children} {d.children === 1 ? "edit or remix" : "edits and remixes"} after it</span>}
          {c.concept_id && <span className="row" style={{ gap: 8 }}><button className="btn small" disabled={busy} onClick={() => send({ action: "make", ids: [c.concept_id], sizes: [c.size], versions: 3 }, "Making 3 more · they show under Make an ad")}>Make 3 more like this</button><span className="tiny dim">uses this exact recipe · {price("creatives.ad_image", 3, 0.01)}</span></span>}
        </div>
        {placements.length > 0 && <div className="card col" style={{ gap: 6 }}><span className="tiny dim">Where it runs</span>
          {placements.map((p) => <span key={p.ad_id} className="row small" style={{ justifyContent: "space-between" }}><span>{p.platform === "meta" ? "Meta" : p.platform} · ad {p.ad_id}</span><span className="tiny dim" title="On its link, so results trace back to this picture">tag {String(p.utm_content).slice(0, 8)}</span></span>)}</div>}
        <div className="card col" style={{ gap: 8 }}><span className="tiny dim">Upload to Meta (paused)</span>
          {!metaOk ? <span className="small">Connect Meta first · <Link href="/connections#meta-publish">Connections → Publish ads</Link></span> : <>
            <span className="row" style={{ gap: 6, flexWrap: "wrap" }}>
              <select className="input" style={{ width: "auto" }} value={adSet} onChange={(e) => setAdSet(e.target.value)} aria-label="Ad set">{(meta.adSets ?? []).map((s: any) => <option key={s.id} value={s.id}>{s.name}{s.campaign ? ` · ${s.campaign}` : ""}</option>)}</select>
              <select className="input" style={{ width: "auto" }} value={cta} onChange={(e) => setCta(e.target.value)} aria-label="Button">{["LEARN_MORE", "SIGN_UP", "BOOK_NOW", "GET_QUOTE", "CONTACT_US", "DOWNLOAD", "SUBSCRIBE", "APPLY_NOW", "REQUEST_TIME"].map((x) => <option key={x} value={x}>{x.replace(/_/g, " ").toLowerCase().replace(/^./, (m) => m.toUpperCase())}</option>)}</select>
            </span>
            <input className="input" value={text} onChange={(e) => setText(e.target.value)} placeholder="Primary text" aria-label="Primary text" />
            <input className="input" value={link} onChange={(e) => setLink(e.target.value)} placeholder="https://… landing page" aria-label="Landing page" />
            <span className="row" style={{ gap: 8 }}><button className="btn primary" disabled={busy || !adSet || !text.trim() || !/^https:\/\//.test(link)} onClick={() => send({ action: "upload", id: c.id, adSetId: adSet, headline: idea?.headline ?? text.slice(0, 80), primaryText: text, link, cta }, "Queued · it uploads paused within a minute")}>Upload paused</button><span className="tiny dim">You turn it on in Connections or on Home</span></span>
          </>}
        </div>
        {msg && <span className="tiny" style={{ color: msg.bad ? "var(--er)" : undefined }} role={msg.bad ? "alert" : undefined}>{msg.text}</span>}
      </div>
    </div>
  );
}
