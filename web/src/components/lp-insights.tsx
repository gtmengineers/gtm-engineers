"use client";
// Ads → pages and Results for one landing page. Both load once on open (no polling); thumbnails render in the browser
// with the shared renderer (lib/lp-render.ts). Numbers: lib/lp-results.ts (lift against the holdout, "Too early" below
// the minimum sample, the crown only when the lead is likely real).
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import "@/app/pages-lp-insights.css";
import { Empty, ErrorLine } from "@/components/ui";
import { LpCanvas } from "@/components/lp-pages/paint";
import { Logo, Pill } from "@/components/lp-pages/common";
import { Drawer, Modal } from "@/components/shell";
import { Icon } from "@/components/icons";
import type { Brand } from "@/lib/lp-render";
import { resolve, type PageVersion } from "@/lib/lp-versions";
import { PLATFORMS, ctrOf, type AdPlatform, type PageAd } from "@/lib/lp-ads";
import { MIN_FILLS, MIN_VISITORS, RANGES, type Range, type ResultRow, type Verdict } from "@/lib/lp-results";
import { MEETING_HINT, meetingsCard, type PageResultsMore } from "@/lib/lp-results-more";
import { useGtm } from "@/lib/gtm";
import { fileSrc } from "@/lib/ad-library";
import type { LpPage } from "@/lib/lp";

type PageModel = Pick<LpPage, "id" | "name" | "status" | "sections" | "parts" | "seo" | "holdout" | "sample"> & { versions: PageVersion[] };
async function api<T>(path: string, body?: unknown): Promise<T> {
  const r = await fetch(path, body === undefined ? { cache: "no-store" } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j?.error ?? "That didn't work. Try again.");
  return j as T;
}
const n = (x: number) => x.toLocaleString("en-US");
const pc = (x: number | null | undefined, d = 1) => (x == null ? "–" : `${(x * 100).toFixed(d)}%`);
const BASE = { id: "base", name: "Base", letter: "B", color: "#8a8a99" };
const COMPANY = { id: "company", name: "Their company page", letter: "C", color: "#3d6df2" };
const verOf = (page: PageModel, id: string) => (id === "base" ? BASE : id === "company" ? COMPANY : page.versions.find((v) => v.id === id) ?? null);
/** A campaign's own screen (ABM ads ↔ pages: its landing link is changed there or here, the same link). */
const campaignHref = (a: { kind: string; ref?: string }) => (a.kind === "abm" ? `/abm/ads/${a.ref}` : `/outbound/ads/${a.ref}`);
const LIVE_AD = "Running on LinkedIn · its link can't change. Make a new campaign to use another page";

// ---- pieces ------------------------------------------------------------------------------------------------------------------
export function Letter({ v, size = 20 }: { v: { letter: string; color: string }; size?: number }) {
  return <span className="lt" style={{ background: v.color, width: size, height: size, fontSize: Math.round(size * 0.5) }}>{v.letter}</span>;
}
const Crown = () => <svg className="lpi-crown" viewBox="0 0 24 24" width="18" height="18" aria-label="Leader"><path d="M3 7l4.5 4L12 4l4.5 7L21 7l-2 12H5L3 7z" fill="currentColor" /></svg>;

/** A version's page, small: rendered in the browser with the shared renderer (shadow root, lazy, queued). */
export function LpThumb({ page, brand, versionId, w = 96, h = 62 }: { page: PageModel; brand: Brand; versionId: string; w?: number; h?: number }) {
  const input = useMemo(() => {
    const p = versionId === "base" ? { ...page, versions: [] } : page;
    const r = resolve(p, versionId === "base" ? {} : { version: versionId }, { preview: true, fill: false });
    return { sections: r.sections, brand, opts: { tagMode: "fill" as const, parts: page.parts, version: r.version, form: { action: "#", disabled: true } } };
  }, [page, brand, versionId]);
  return <LpCanvas input={input} lazy className="lpi-thumb" style={{ width: w, height: h }} label={`${verOf(page, versionId)?.name ?? "Base"} version`} />;
}

/** The bar on top: back to Pages, the page, its state, its other screens (the same bar as Company pages and Preview). */
function Top({ page, here, title, sub, right }: { page: PageModel; here: "ads" | "results"; title: string; sub: ReactNode; right?: ReactNode }) {
  const id = page.id;
  return <>
    <div className="spread" style={{ gap: 10, flexWrap: "wrap" }}>
      <span className="crumb"><Link href="/pages" className="row" style={{ gap: 4 }}><Icon name="back" size={14} />Landing pages</Link><b>{page.name}</b><Pill s={page.status === "live" ? "pagelive" : "draft"} /></span>
      <span className="acts">
        <Link className="btn small" href={`/pages/${id}`}><Icon name="pen" size={14} />Edit page</Link>
        <Link className="btn small" href={`/pages/${id}/companies`}><Icon name="users" size={14} />Company pages</Link>
        <Link className={`btn small${here === "ads" ? " on" : ""}`} href={`/pages/${id}/ads`} aria-current={here === "ads" ? "page" : undefined}><Icon name="megaphone" size={14} />Ads → pages</Link>
        <Link className={`btn small${here === "results" ? " on" : ""}`} href={`/pages/${id}/results`} aria-current={here === "results" ? "page" : undefined}><Icon name="trending" size={14} />Results</Link>
      </span>
    </div>
    <div className="ph2"><div><h1>{title}</h1><div className="sub">{sub}</div></div>{right}</div>
  </>;
}
function CopyLink({ link }: { link: string }) {
  const [done, setDone] = useState(false);
  return <button className="btn small" title={link} onClick={() => { void navigator.clipboard?.writeText(link).then(() => { setDone(true); setTimeout(() => setDone(false), 1500); }); }}><Icon name={done ? "check" : "link"} size={13} />{done ? "Copied" : "Copy link"}</button>;
}

// ---- Ads → pages -------------------------------------------------------------------------------------------------------------
type BoardAd = PageAd & { link: string; problems: string[]; alsoByUtm: boolean; campaignStatus?: string; live?: boolean; accountId?: string | null };
type Board = {
  page: PageModel; brand: Brand; url: string; demo: boolean;
  rates: Record<string, { visitors: number; fills: number; rate: number | null }>;
  ads: BoardAd[];
  /** ABM campaigns landing somewhere else (id "linkedin:…" / "abm:…"); `lands` = where they go now. */
  campaigns: { id: string; kind: "linkedin" | "abm"; name: string; status: string; live: boolean; headline: string; clicks: number; impressions: number; suggest: string | null; accountId: string | null; lands: string; warnings: string[] }[];
  made?: string;
};
const platformLabel = (p: AdPlatform) => PLATFORMS.find((x) => x.id === p)?.label ?? "Other";

export function AdsBoard({ id }: { id: string }) {
  const router = useRouter();
  const [b, setB] = useState<Board | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState("");
  const [adding, setAdding] = useState(false);
  const load = useCallback(() => { setErr(""); api<Board>(`/api/abm/lp/pages/${id}/ads`).then(setB).catch((e) => setErr(e.message)); }, [id]);
  useEffect(load, [load]);
  const change = async (body: object, key: string) => {
    setBusy(key); setErr("");
    try { const r = await api<Board>(`/api/abm/lp/pages/${id}/ads`, body); setB(r); return r; } catch (e) { setErr((e as Error).message); return null; } finally { setBusy(""); }
  };
  if (!b) return <div className="lpx lpi">{err ? <ErrorLine onRetry={load}>{err}</ErrorLine> : <div className="lpi-skel" />}</div>;
  const versions = [BASE, ...b.page.versions];
  return (
    <div className="lpx lpi">
      <Top page={b.page} here="ads" title="Ads → pages" sub="Every ad lands on the version that says what the ad said"
        right={<button className="btn primary" onClick={() => setAdding(true)}><Icon name="plus" size={14} />Connect an ad</button>} />
      {b.page.status !== "live" && <div className="lpi-note"><Icon name="info" size={14} />Page isn&apos;t live yet. Links work once you publish.</div>}
      {err && <ErrorLine>{err}</ErrorLine>}
      {b.ads.length === 0 ? <Empty icon="megaphone" title="No ads yet" text="Connect a LinkedIn campaign, an approved ad, or any ad's link" action={<button className="btn small" onClick={() => setAdding(true)}>Connect an ad</button>} /> :
        <div className="lpi-board">
          {b.ads.map((a) => {
            const v = verOf(b.page, a.versionId) ?? BASE;
            const cmp = a.kind === "linkedin" || a.kind === "abm";
            const rate = b.rates[a.versionId];
            const ctr = ctrOf(a);
            return (
              <div className="lpi-adrow" key={a.id}>
                <div className="lpi-adcard">
                  <AdArt ad={a} color={v.color} />
                  <div className="lpi-admeta">
                    <b title={a.name}>{a.headline || a.name}</b>
                    <span className="dim">{platformLabel(a.platform)} · {cmp ? <>Campaign: <Link className="lnk" href={campaignHref(a)}>{a.name}</Link></> : a.kind === "creative" ? "Approved ad" : `utm_campaign=${a.campaign}`}</span>
                    <span className="dim" title={a.impressions ? `${n(a.clicks ?? 0)} clicks from ${n(a.impressions)} impressions` : "No numbers from the ad platform yet"}>
                      {ctr != null ? <>CTR {pc(ctr)} · {n(a.clicks ?? 0)} clicks</> : a.clicks ? <>{n(a.clicks)} clicks</> : "CTR not known yet"}</span>
                  </div>
                </div>
                <span className="lpi-arrow" aria-hidden="true">→</span>
                <div className="lpi-pgcard">
                  <LpThumb page={b.page} brand={b.brand} versionId={b.page.versions.some((x) => x.id === a.versionId) ? a.versionId : "base"} />
                  <div className="lpi-pgmeta">
                    <label className="lpi-vsel" title="Which version this ad lands on">
                      <Letter v={v} size={18} />
                      <select value={a.versionId} disabled={!!busy || !!a.live} title={a.live ? LIVE_AD : undefined} onChange={(e) => void change({ action: "update", id: a.id, versionId: e.target.value }, a.id)} aria-label="Lands on">
                        {cmp && a.accountId && <option value="company">Their company page</option>}
                        {versions.map((x) => <option key={x.id} value={x.id}>{x.name}{x.id !== "base" && (x as PageVersion).status === "draft" ? " (draft)" : ""}</option>)}
                        {!verOf(b.page, a.versionId) && <option value={a.versionId}>Deleted version</option>}
                      </select>
                    </label>
                    <span className="lpi-url" title={a.link}>{a.link.replace(/^https?:\/\//, "")}</span>
                    <span className="small"><b>{pc(rate?.rate)}</b> <span className="dim" title={rate ? `${n(rate.fills)} form fills from ${n(rate.visitors)} visitors, last 30 days` : "No visits yet"}>form fills</span>
                      {a.alsoByUtm && <span className="dim" title="The version's own rules also catch this ad's utm"> · utm matches</span>}</span>
                    {a.problems.filter((p) => p !== "Page isn't live yet").map((p) => <span key={p} className="lpi-warn">{p}</span>)}
                    {a.live && <span className="lpi-warn">{LIVE_AD}</span>}
                  </div>
                  <div className="lpi-pgact">
                    <CopyLink link={a.link} />
                    <button className="btn small" disabled={!!busy || !!a.live} title="A new version for this ad's audience (its utm_campaign), then your Claude makes it"
                      onClick={async () => { const r = await change({ action: "make", id: a.id }, a.id); if (r?.made) router.push(`/pages/${id}?version=${encodeURIComponent(r.made)}&make=1`); }}>
                      <Icon name="sparkles" size={13} />{busy === a.id ? "Making…" : "Make a version for this ad"}</button>
                    {cmp ? <Link className="btn ghost small" href={campaignHref(a)} title="Open the campaign">Open campaign</Link>
                      : <button className="btn ghost small" disabled={!!busy} title="Take this ad off the board" onClick={() => void change({ action: "remove", id: a.id }, a.id)}><Icon name="x" size={13} /></button>}
                  </div>
                </div>
              </div>
            );
          })}
        </div>}
      {b.campaigns.length > 0 && (
        <div className="lpi-sec">
          <h2>Campaigns landing somewhere else</h2>
          <div className="lpi-plain">{b.campaigns.map((c) => (
            <div key={c.id} className="lpi-camp">
              <span className="lpi-camp-n"><b>{c.headline || c.name}</b><span className="dim small">{c.name} · {c.status}{c.impressions ? ` · ${n(c.clicks)} clicks` : ""}</span>
                <span className="small">{c.warnings.includes(c.lands) ? null : <>Lands on {c.lands}</>}{c.warnings.map((w, i) => <span key={w} className="lpi-warn">{i || !c.warnings.includes(c.lands) ? " · " : ""}{w}</span>)}</span>
                {c.live && <span className="lpi-warn">{LIVE_AD}</span>}</span>
              <SendTo versions={c.accountId ? [COMPANY, ...versions] : versions} suggest={c.suggest} busy={!!busy || c.live} onSend={(versionId) => void change({ action: "add", kind: c.kind, ref: c.id, versionId }, c.id)} />
            </div>))}</div>
        </div>)}
      {adding && <ConnectAd board={b} onClose={() => setAdding(false)} onAdd={async (body) => { const r = await change({ action: "add", ...body }, "add"); if (r) setAdding(false); }} />}
      {b.demo && <div className="tiny dim" style={{ marginTop: 12 }}>Sample numbers until real visits arrive</div>}
    </div>
  );
}
function SendTo({ versions, suggest, busy, onSend }: { versions: { id: string; name: string }[]; suggest: string | null; busy: boolean; onSend: (v: string) => void }) {
  const [v, setV] = useState(suggest ?? "base");
  return <span className="row" style={{ gap: 6 }}>
    <select className="input lpi-select" value={v} onChange={(e) => setV(e.target.value)} aria-label="Version">{versions.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select>
    <button className="btn small" disabled={busy} onClick={() => onSend(v)}>Send to this version</button>
  </span>;
}
function AdArt({ ad, color }: { ad: PageAd; color: string }) {
  if (ad.image) return /* eslint-disable-next-line @next/next/no-img-element */ <img className="lpi-adimg" src={ad.image} alt="" />;
  return <span className="lpi-adimg lpi-adtxt" style={{ background: `linear-gradient(160deg, ${color}, #12121a)` }}>{ad.headline || ad.name}</span>;
}

function ConnectAd({ board, onClose, onAdd }: { board: Board; onClose: () => void; onAdd: (b: object) => Promise<void> }) {
  const g = useGtm();
  const [tab, setTab] = useState<"linkedin" | "creative" | "link">(board.campaigns.length ? "linkedin" : "link");
  const [versionId, setVersion] = useState("base");
  const [name, setName] = useState(""); const [platform, setPlatform] = useState<AdPlatform>("google");
  const [clicks, setClicks] = useState(""); const [impr, setImpr] = useState("");
  const versions = [BASE, ...board.page.versions];
  const onBoard = new Set(board.ads.map((a) => `${a.kind}:${a.ref}`));
  const made = (g.creatives.made ?? []).filter((m) => m.state === "approved" && !onBoard.has(`creative:${m.id}`));
  const items = g.creatives.items.filter((c) => c.state === "approved" && !onBoard.has(`creative:${c.id}`));
  const vpick = <label className="lpi-field"><span>Lands on</span><select className="input" value={versionId} onChange={(e) => setVersion(e.target.value)}>{versions.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>;
  return (
    <Modal onClose={onClose}>
      <div className="col" style={{ gap: 14 }}>
        <h2 style={{ margin: 0 }}>Connect an ad</h2>
        <div className="chips" role="tablist">
          <button className={tab === "linkedin" ? "on" : ""} onClick={() => setTab("linkedin")}>LinkedIn campaigns {board.campaigns.length}</button>
          <button className={tab === "creative" ? "on" : ""} onClick={() => setTab("creative")}>Approved ads {made.length + items.length}</button>
          <button className={tab === "link" ? "on" : ""} onClick={() => setTab("link")}>Any ad platform</button>
        </div>
        {vpick}
        {tab === "linkedin" && (board.campaigns.length ? <div className="lpi-pick">{board.campaigns.map((c) => (
          <button key={c.id} className="lpi-pickrow" disabled={c.live} title={c.live ? LIVE_AD : undefined} onClick={() => void onAdd({ kind: c.kind, ref: c.id, versionId })}><b>{c.headline || c.name}</b><span className="dim small">{c.name} · {c.status} · lands on {c.lands}</span></button>))}</div>
          : <Empty icon="megaphone" title="No LinkedIn campaigns" text="Make one in ABM › LinkedIn ads" />)}
        {tab === "creative" && (made.length + items.length ? <div className="lpi-pick">
          {made.map((m) => <button key={m.id} className="lpi-pickrow" onClick={() => void onAdd({ kind: "creative", ref: m.id, name: m.headline, headline: m.headline, image: fileSrc(m.key), platform: "linkedin", versionId })}>
            {/* eslint-disable-next-line @next/next/no-img-element */}<img src={fileSrc(m.key)} alt="" className="lpi-pickimg" /><b>{m.headline}</b><span className="dim small">{m.kind === "video" ? "Video" : "Picture"}</span></button>)}
          {items.map((c) => <button key={c.id} className="lpi-pickrow" onClick={() => void onAdd({ kind: "creative", ref: c.id, name: c.title || c.headline, headline: c.headline, platform: "linkedin", versionId })}><b>{c.headline}</b><span className="dim small">{c.title}</span></button>)}
        </div> : <Empty icon="image" title="No approved ads" text="Approve one in Creatives" action={<Link className="btn small" href="/creatives/ads">Make an ad</Link>} />)}
        {tab === "link" && <form className="col" style={{ gap: 10 }} onSubmit={(e) => { e.preventDefault(); void onAdd({ kind: "link", name, platform, versionId, clicks: clicks || undefined, impressions: impr || undefined }); }}>
          <label className="lpi-field"><span>Ad name</span><input className="input" value={name} onChange={(e) => setName(e.target.value)} placeholder="The ad's headline" maxLength={80} required /></label>
          <label className="lpi-field"><span>Platform</span><select className="input" value={platform} onChange={(e) => setPlatform(e.target.value as AdPlatform)}>{PLATFORMS.map((p) => <option key={p.id} value={p.id}>{p.label}</option>)}</select></label>
          <div className="row" style={{ gap: 10 }}>
            <label className="lpi-field" style={{ flex: 1 }}><span title="Optional, from the ad platform">Clicks</span><input className="input" inputMode="numeric" value={clicks} onChange={(e) => setClicks(e.target.value.replace(/\D/g, ""))} /></label>
            <label className="lpi-field" style={{ flex: 1 }}><span title="Optional, for CTR">Impressions</span><input className="input" inputMode="numeric" value={impr} onChange={(e) => setImpr(e.target.value.replace(/\D/g, ""))} /></label>
          </div>
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button type="button" className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!name.trim()}>Add the ad</button></div>
        </form>}
      </div>
    </Modal>
  );
}

// ---- Results -----------------------------------------------------------------------------------------------------------------
type ResultsResp = { page: PageModel; brand: Brand; results: PageResultsMore };
const tone = (v: Verdict): "good" | "bad" | "warn" | "mute" => v.tone;
function VerdictTag({ v }: { v: Verdict }) {
  const t = tone(v) === "bad" ? "warn" : tone(v) === "mute" && v.label === "Too early" ? "warn" : tone(v);
  return <span className={`pill ${t}`} title={v.why}><i />{v.label}{v.confidence != null && v.label !== "No clear difference" ? ` · ${v.confidence >= 99 ? ">99" : v.confidence}%` : ""}</span>;
}
const pts = (v: Verdict) => (v.pts == null ? "–" : `${v.pts >= 0 ? "+" : ""}${v.pts.toFixed(1)} pts`);
function money(x: number, cur: string) {
  try { return new Intl.NumberFormat("en-US", { style: cur ? "currency" : "decimal", currency: cur || undefined, notation: "compact", maximumFractionDigits: 1 }).format(x); } catch { return n(Math.round(x)); }
}
const when = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "–");
const whenTime = (iso: string) => new Date(iso).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });

export function ResultsView({ id }: { id: string }) {
  const [range, setRange] = useState<Range>(30);
  const [d, setD] = useState<ResultsResp | null>(null);
  const [err, setErr] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const load = useCallback(() => { setErr(""); api<ResultsResp>(`/api/abm/lp/pages/${id}/results?range=${range}`).then(setD).catch((e) => setErr(e.message)); }, [id, range]);
  useEffect(load, [load]);
  if (!d) return <div className="lpx lpi">{err ? <ErrorLine onRetry={load}>{err}</ErrorLine> : <div className="lpi-skel" />}</div>;
  const r = d.results;
  const co = open ? r.companyRows.find((c) => c.id === open) : null;
  const rows = [...r.rows].sort((a, b) => (a.kind === "base" ? 1 : 0) - (b.kind === "base" ? 1 : 0) || (b.rate ?? -1) - (a.rate ?? -1));
  return (
    <div className="lpx lpi">
      <Top page={d.page} here="results" title={`Results · ${d.page.name}`}
        sub={<span title="Held-out visitors matched a version but saw Base, so the lift is measured against people like them">Last {r.range} days · {r.holdout}% of matched visitors see Base to measure the lift</span>}
        right={<div className="seg" role="group" aria-label="Range">{RANGES.map((x) => <button key={x} className={range === x ? "on" : ""} onClick={() => setRange(x)}>{x} days</button>)}</div>} />
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="lpi-stats">
        <Card k="Visitors" v={n(r.totals.visitors)} d={<span className="dim">{n(r.totals.views)} views</span>} />
        <Card k="Form fills" v={n(r.totals.fills)} d={<span className="dim">{pc(r.totals.rate)} of visitors</span>} />
        <Card k="Lift vs Base" v={r.lift ? pts(r.lift) : "–"} hint={r.lift?.why ?? "No version has had visitors yet"} d={r.lift ? <VerdictTag v={r.lift} /> : <span className="dim">No versions live</span>} />
        <Card k="Companies engaged" v={n(r.companies.engaged)} d={<span className="dim">of {n(r.companies.targets)}</span>} hint="Target companies that opened their company page" />
        {r.meetings && (r.meetings.crm || r.meetings.n > 0) && (() => { const mc = meetingsCard(r.meetings); return <Card k={mc.k} v={n(mc.v)} hint={mc.hint} d={<span className="dim">{n(r.meetings.fills)} filled the form</span>} />; })()}
        {r.pipeline && <Card k="Pipeline from engaged" v={money(r.pipeline.engaged, r.pipeline.currency)} hint={`CRM deals created in these ${r.range} days at companies that engaged (${money(r.pipeline.perEngaged, r.pipeline.currency)} each) vs the other target companies (${money(r.pipeline.perRest, r.pipeline.currency)} each). Shows what moved together, not what caused it.`}
          d={r.pipeline.ratio ? <span className="good">{r.pipeline.ratio.toFixed(1)}× the rest</span> : <span className="dim">{r.pipeline.rest ? `${money(r.pipeline.rest, r.pipeline.currency)} at the rest` : "none at the rest"}</span>} />}
      </div>

      <div className="lpi-lead" role="table" aria-label="Versions">
        <div className="lpi-lrow lpi-lhead" role="row"><span /><span>Page</span><span>Version</span><span className="num">Visitors</span><span className="num">Form fills</span><span className="num">Rate</span><span className="num" title={`Against its own held-out visitors · needs ${MIN_VISITORS} visitors on each side and ${MIN_FILLS} form fills`}>Lift</span></div>
        {rows.map((x) => <LeadRow key={x.id} x={x} crown={r.leader === x.id} page={d.page} brand={d.brand} />)}
      </div>

      <div className="lpi-sec">
        <h2>Companies <span className="dim" style={{ fontWeight: 400 }}>{r.companyRows.length}</span></h2>
        {r.companyRows.length === 0 ? <Empty icon="building" title="No company has opened its page yet" text="Send company links from Company pages" /> :
          <table className="dt lpi-co"><thead><tr><th>Company</th><th>Version</th><th className="lpi-fv">First view</th><th className="num">Views</th><th className="lpi-rt" title="The furthest section they scrolled to">Read to</th><th>{r.meetings?.crm || r.meetings?.n ? "Meeting" : "Form"}</th></tr></thead>
            <tbody>{r.companyRows.map((c) => (
              <tr key={c.id} className="click" onClick={() => setOpen(c.id)} tabIndex={0} onKeyDown={(e) => e.key === "Enter" && setOpen(c.id)}>
                <td><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}><Logo name={c.name} src={c.logo} small /><b>{c.name}</b></span></td>
                <td><span className="vdot"><i style={{ background: c.color }} />{c.versionName}</span></td>
                <td className="lpi-fv">{when(c.firstView)}</td><td className="num">{n(c.views)}</td>
                <td className="lpi-rt">{c.readTo ? <span title={c.seen ? `${c.seen} of ${c.sections} sections seen` : undefined}>{c.readTo}</span> : <span className="dim">–</span>}</td>
                <td>{c.meeting ? <span className="pill good" title={MEETING_HINT[c.meeting.source]}><i />{c.meeting.label}</span> : c.booked ? <span className="pill" title="Filled the page's form"><i />Form fill</span> : <span className="dim">–</span>}</td>
              </tr>))}</tbody></table>}
      </div>
      {r.demo && <div className="tiny dim" style={{ marginTop: 12 }}>Sample numbers until real visits arrive</div>}
      {co && <Drawer onClose={() => setOpen(null)}>
        <div className="row" style={{ justifyContent: "space-between" }}><span className="row" style={{ gap: 10 }}><Logo name={co.name} src={co.logo} /><b style={{ fontSize: 16 }}>{co.name}</b></span><button className="btn ghost small" onClick={() => setOpen(null)} aria-label="Close"><Icon name="x" size={14} /></button></div>
        <span className="vdot"><i style={{ background: co.color }} />{co.versionName} · {n(co.views)} views{co.booked ? " · filled the form" : ""}</span>
        {co.readTo && <span className="small" title={`The furthest section they scrolled to${co.seen ? ` · ${co.seen} of ${co.sections} sections seen` : ""}`}>Read to: <b>{co.readTo}</b>{co.seen ? <span className="dim"> · {co.seen} of {co.sections} sections</span> : null}</span>}
        {co.meeting && <span className="small" title={MEETING_HINT[co.meeting.source]}><b style={{ color: "var(--ok)" }}>{co.meeting.label}</b><span className="dim"> · {whenTime(co.meeting.at)}</span></span>}
        <Link className="btn small" style={{ justifySelf: "start", width: "fit-content" }} href={`/pages/${id}/preview?as=${encodeURIComponent(`c:${co.id}`)}`}><Icon name="eye" size={13} />Preview their page</Link>
        <ol className="lpi-tl">{co.events.map((e, i) => <li key={i} className={e.kind}><span>{e.kind === "form" ? "Filled the form" : "Viewed the page"}<span className="dim"> · {e.version}</span></span><span className="dim small">{whenTime(e.at)}</span></li>)}</ol>
        {co.events.length >= 30 && <span className="tiny dim">Latest 30 shown</span>}
      </Drawer>}
    </div>
  );
}
function Card({ k, v, d, hint }: { k: string; v: ReactNode; d?: ReactNode; hint?: string }) {
  return <div className="lpi-stat" title={hint}><span className="k">{k}</span><span className="v">{v}</span>{d && <span className="d">{d}</span>}</div>;
}
function LeadRow({ x, crown, page, brand }: { x: ResultRow; crown: boolean; page: PageModel; brand: Brand }) {
  const thumbId = x.kind === "audience" ? x.id : "base";
  return (
    <div className="lpi-lrow" role="row">
      <span>{crown && <Crown />}</span>
      <Link href={`/pages/${page.id}/preview?as=${encodeURIComponent(x.kind === "audience" ? `v:${x.id}` : "base")}`} title={`Preview ${x.name}`} className="lpi-tlink"><LpThumb page={page} brand={brand} versionId={thumbId} w={92} h={58} /></Link>
      <span className="lpi-vname"><Letter v={x} />{x.name}{x.kind === "base" && <span className="dim small" title="Visitors who matched no version, plus the held-out ones"> · everyone else</span>}</span>
      <span className="num">{n(x.visitors)}</span>
      <span className="num">{n(x.fills)}</span>
      <span className="num lpi-conv">{pc(x.rate)}</span>
      <span className="num">{x.lift ? <span className="col" style={{ alignItems: "flex-end", gap: 2 }}><VerdictTag v={x.lift} />{x.lift.pts != null && <span className="tiny dim">{pts(x.lift)}{x.lift.incremental ? ` · ${x.lift.incremental > 0 ? "+" : ""}${n(x.lift.incremental)} fills` : ""}</span>}</span> : <span className="dim">–</span>}</span>
    </div>
  );
}
