"use client";
// New page: 48 designs (lib/lp-themes.ts), each thumbnail the top of the page, a filter by page type with counts, and
// "Use my brand colors". Click to pick, then "Use <name>" (double-click uses it at once). Other starts: describe a page,
// an ad, ABM accounts, a campaign or a page you like. Real B2B pages for ideas sit below.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { ErrorLine } from "@/components/ui";
import type { LpPage } from "@/lib/lp";
import { PagePicture } from "@/components/page-picture";
import { EXAMPLES, TYPES, type Example } from "@/lib/lp-examples";
import { baseOfType, templateForBrief } from "@/lib/lp-gallery";
import { TEMPLATES } from "@/lib/lp";
import { DESIGNS, DESIGN_TYPES, designTheme, designTypeLabel, type Design } from "@/lib/lp-designs";
import { swatchOf, themeOf } from "@/lib/lp-themes";
import { api, createError, IAd, IExt } from "./common";
import { useGtm } from "@/lib/gtm";
import { fileSrc } from "@/lib/ad-library";
import { useAbmFlow } from "@/lib/abm-flow-store";
import { STAGES, STAGE_LABEL } from "@/lib/abm-flow";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

type Way = "brief" | "ad" | "abm" | "campaign" | "link";
const WAYS: { k: Exclude<Way, "brief">; label: string; icon: React.ReactNode; ph: string; prefix: string; tpl?: string }[] = [
  { k: "ad", label: "From an ad", icon: <IAd s={13} />, ph: "Paste the ad’s headline and text. The page will say what the ad said…", prefix: "A landing page that matches this ad, same promise and words: ", tpl: "demo" },
  { k: "abm", label: "From ABM accounts", icon: <Icon name="users" size={13} />, ph: "Which accounts and what they should do, e.g. “Tier 1 manufacturers, book a call with their rep”…", prefix: "A 1:1 page for each target account: ", tpl: "one" },
  { k: "campaign", label: "From a campaign", icon: <Icon name="megaphone" size={13} />, ph: "The campaign: its name, the offer and who it’s for…", prefix: "A landing page for this campaign: " },
  { k: "link", label: "From a page you like (link)", icon: <Icon name="image" size={13} />, ph: "https://… a page you like. We copy how it’s built, in your brand", prefix: "" },
];
const label = (x: Example) => (!x.url ? `For ${x.target}` : x.target ? `${x.company} for ${x.target}` : x.company);
const typeOf = (k: string) => TYPES.find((t) => t.key === k);
const nameFrom = (brief: string) => { const w = brief.trim().replace(/\s+/g, " "); const s = w.length > 56 ? `${w.slice(0, 56).replace(/\s\S*$/, "")}…` : w; return s.charAt(0).toUpperCase() + s.slice(1); };
/** Design types → the real-page types below (Event → Webinar or event, Pricing → Free trial). */
const EXAMPLE_TYPE: Record<string, string> = { event: "webinar", pricing: "trial" };
/** A design's swatch: its own two colors, or the brand's when "Use my brand colors" is on. */
const THEME_OF = Object.fromEntries(DESIGNS.map((d) => [d.key, themeOf(designTheme(d))]));
const BRAND_KEY = "lp-gallery-brand";
/** The thumbnail is the top of the page drawn at 1040 × 650 (desktop layout), scaled to the card. */
const TW = 1040, TH = 650;

export function NewPage() {
  const router = useRouter(); const g = useGtm();
  const [way, setWay] = useState<Way>("brief"); const [open, setOpen] = useState(false);
  const [text, setText] = useState(""); const [dtype, setDtype] = useState("");
  const [brand, setBrand] = useState(false);
  const [sel, setSel] = useState(DESIGNS[0]!.key);
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const [steps, setSteps] = useState<null | { made?: string; writing?: boolean; wait?: string; pageId?: string; next?: string }>(null);
  const [big, setBig] = useState<Example | null>(null);
  const [fromAbm, setFromAbm] = useState(false);
  // From ABM accounts: pick which accounts first, then the design; the company pages open with them picked.
  const abm = useAbmFlow();
  const segs = useMemo(() => [
    { k: "1:1", label: "1:1 accounts", ids: abm.accounts.filter((a) => a.priority === "1:1") },
    { k: "1:few", label: "1:few accounts", ids: abm.accounts.filter((a) => a.priority === "1:few") },
    ...STAGES.filter((st) => st !== "won").map((st) => ({ k: st, label: STAGE_LABEL[st], ids: abm.accounts.filter((a) => a.stage === st) })),
    { k: "all", label: "Every target account", ids: abm.accounts },
  ].filter((x) => x.ids.length), [abm.accounts]);
  const [seg, setSeg] = useState("1:1");
  const segAccs = (segs.find((x) => x.k === seg) ?? segs[0])?.ids ?? [];
  const grid = useRef<HTMLDivElement>(null); const [k, setK] = useState(0.21);
  const designs = useMemo(() => DESIGNS.filter((d) => !dtype || d.type === dtype), [dtype]);
  const etype = EXAMPLE_TYPE[dtype] ?? dtype;
  const shown = useMemo(() => EXAMPLES.filter((x) => !etype || x.type === etype), [etype]);
  const w = WAYS.find((x) => x.k === way);
  const picked = DESIGNS.find((d) => d.key === sel) ?? DESIGNS[0]!;
  const brandDots: string[] = (g.creatives.brand?.colors ?? []).filter((c: string) => /^#[0-9a-f]{6}$/i.test(c)).slice(0, 2);

  // Opened from an ad ("Make a page for this ad") or ABM › New page: that start, picked.
  useEffect(() => {
    const q = new URLSearchParams(window.location.search); const f = q.get("from");
    if (f === "ad" || f === "campaign" || f === "link") { setWay(f); setOpen(true); const t = q.get("text"); if (t) setText(t); }
    if (f === "abm") { setWay("abm"); setFromAbm(true); setDtype("one"); setSel(DESIGNS.find((d) => d.type === "one")!.key); }
    try { setBrand(localStorage.getItem(BRAND_KEY) === "1"); } catch { /* private window: off */ }
  }, []);
  // One scale for every thumbnail: the card's width over the page's.
  useEffect(() => {
    const el = grid.current; if (!el) return;
    const fit = () => { const c = el.querySelector<HTMLElement>(".dthumb"); if (c) setK(c.clientWidth / TW); };
    fit(); const ro = new ResizeObserver(fit); ro.observe(el); return () => ro.disconnect();
  }, []);
  /** A type filter; the picked design follows when it isn't in the type. */
  const pickType = (t: string) => { setDtype(t); if (t && DESIGNS.find((d) => d.key === sel)?.type !== t) setSel(DESIGNS.find((d) => d.type === t)?.key ?? sel); };
  const flipBrand = () => { const v = !brand; setBrand(v); try { localStorage.setItem(BRAND_KEY, v ? "1" : "0"); } catch { /* fine */ } };

  const make = async (b: object, key: string): Promise<LpPage | null> => {
    setBusy(key); setErr("");
    try { return (await api<{ page: LpPage }>("/api/abm/lp/pages", b)).page; }
    catch (e) { setErr(createError(e)); setBusy(""); return null; }
  };
  /** One of our full-page designs (its own colors, or the brand's), then the editor (ABM: its company pages). */
  const applyDesign = async (d: Design) => {
    const p = await make({ from: "design", design: d.key, brandColors: brand, name: `${designTypeLabel(d.type)} · ${d.name}` }, d.key);
    if (p) router.push(fromAbm ? `/pages/${p.id}/companies${segAccs.length ? `?pick=${encodeURIComponent(segAccs.map((a) => a.domain).join(","))}` : ""}` : `/pages/${p.id}`);
  };
  /** A page from a gallery type: that type's layout in the customer's brand, then the editor. */
  const use = async (x: Example) => {
    const t = typeOf(x.type);
    const p = await make({ from: "template", template: t?.base ?? "demo", name: `${t?.label ?? "Page"} · like ${x.url ? x.company : x.target}` }, x.id);
    if (p) router.push(`/pages/${p.id}`);
  };
  /** Describe the page: made from the layout the brief needs, then the customer's Claude fills the words (Make). */
  const describe = async () => {
    const t = text.trim();
    if (way === "link") { const p = await make({ from: "link", url: t, template: etype ? baseOfType(etype) : undefined }, "send"); if (p) router.push(`/pages/${p.id}`); return; }
    const brief = `${w?.prefix ?? ""}${t}`;
    const tpl = w?.tpl ?? (etype && typeOf(etype) ? baseOfType(etype) : templateForBrief(t));
    const p = await make({ from: "brief", brief, template: tpl, name: nameFrom(t), write: false }, "send");
    if (!p) return;
    // Made from an approved ad (Creatives › Make a page for this ad): the ad is connected to the page's Base (Ads → pages).
    const adId = way === "ad" ? new URLSearchParams(window.location.search).get("ad") : null;
    const ad = adId ? (g.creatives.made ?? []).find((m) => m.id === adId) : undefined;
    if (ad) await api(`/api/abm/lp/pages/${p.id}/ads`, { action: "add", kind: "creative", ref: ad.id, name: ad.headline, headline: ad.headline, image: fileSrc(ad.key), platform: "linkedin", versionId: "base" }).catch(() => null);
    const next = way === "abm" ? `/pages/${p.id}/companies` : `/pages/${p.id}`;
    const made = TEMPLATES.find((x) => x.key === tpl)?.name ?? "page";
    setSteps({ made, writing: true, pageId: p.id, next });
    const waitWords = (e: unknown) => { const st = (e as { status?: number }).status; setSteps({ made, pageId: p.id, next, wait: st === 404 || st === 405 || st === 409 ? "Your Claude will fill the words when connected" : (e as Error).message }); setBusy(""); };
    try {
      // The Make endpoint (pipeline/abm-lp/make.ts) runs in the background on the customer's Claude; the editor shows it.
      await api(`/api/abm/lp/pages/${p.id}/audience/base/make`, { instruction: brief });
      router.push(next);
    } catch (e) {
      // Make covers audience versions; the base page's words come from the brief (same Claude, written here).
      if ((e as { status?: number }).status !== 404) return waitWords(e);
      try { await api(`/api/abm/lp/pages/${p.id}/brief`, {}); router.push(next); } catch (e2) { waitWords(e2); }
    }
  };
  const ready = way === "link" ? /^https:\/\/\S+\.\S+/.test(text.trim()) : text.trim().length >= 10;
  const src = (d: Design, top: boolean) => `/api/abm/lp/designs/${d.key}/preview?${top ? "top=1&" : ""}${brand ? "brand=1" : ""}`;
  const dots = (d: Design): string[] => { const t = THEME_OF[d.key]; return brand && brandDots.length ? brandDots : t ? swatchOf(t) : []; };

  return (
    <div className="lpx dgx">
      <div className="dgh">
        <div>
          <span className="crumb"><Link href={fromAbm ? "/abm/pages" : "/pages"} className="row" style={{ gap: 4 }}><Icon name="back" size={14} />{fromAbm ? "ABM pages" : "Landing pages"}</Link><span className="dim">›</span><span>New page</span></span>
          <h1>Our designs <span className="small dim">{DESIGNS.length} designs · ready to edit</span></h1>
        </div>
        <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
          <label className="bsw" title="Off: each design in its own colors. On: your brand colors, same design.">
            {brandDots.length > 0 && <span className="sw">{brandDots.map((c) => <i key={c} style={{ background: c }} />)}</span>}
            Use my brand colors
            <button type="button" role="switch" aria-checked={brand} className={`tg${brand ? " on" : ""}`} onClick={flipBrand}><i /></button>
          </label>
          <button className="btn" onClick={() => setOpen(!open)}><Icon name="sparkles" size={14} />{open ? "Back to designs" : "Describe a page instead"}</button>
        </div>
      </div>

      {open && <form className="prompt" onSubmit={(e) => { e.preventDefault(); if (ready && !busy) void describe(); }}>
        <span className="title"><Icon name="sparkles" size={15} />{way === "link" ? "A page you like" : w ? w.label : "Describe the page"}</span>
        <div className="ta">
          {way === "link"
            ? <input className="u" value={text} onChange={(e) => setText(e.target.value)} placeholder={w!.ph} aria-label="Link to a page you like" autoFocus />
            : <textarea value={text} onChange={(e) => setText(e.target.value)} rows={2} aria-label="Describe the page" autoFocus
                placeholder={w?.ph ?? "A page for our Contract Risk Playbook, for legal and procurement teams, with our best customer story…"}
                onKeyDown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && ready && !busy) { e.preventDefault(); void describe(); } }} />}
          <button className="send" type="submit" disabled={!ready || !!busy} aria-label={way === "link" ? "Build it in my brand" : "Make the page"} title={way === "link" ? "Build it in my brand" : "Make the page"}>
            {busy === "send" ? <span className="spin" /> : <Icon name="send" size={15} />}</button>
        </div>
        <div className="tchips entry">{WAYS.map((x) => <button type="button" key={x.k} className={`tchip ${way === x.k ? "on" : ""}`} onClick={() => { setWay(way === x.k ? "brief" : x.k); setErr(""); }}>{x.icon}{x.label}</button>)}</div>
        <LiveStatus className="sr-only">{steps ? `Page made from the ${steps.made} layout, in your brand${steps.writing ? ". Your Claude is writing the words from your brief…" : ""}${steps.wait ? `. ${steps.wait}` : ""}` : ""}</LiveStatus>
        {steps && <div className="working">
          <div><Icon name="check" size={14} />Page made from the {steps.made} layout, in your brand</div>
          {steps.writing && <div><span className="spin" />Your Claude is writing the words from your brief…</div>}
          {steps.wait && <div style={{ color: "var(--wn)" }}><Icon name="clock" size={14} />{steps.wait}</div>}
          {steps.wait && <div><Link className="btn small" href={steps.next ?? `/pages/${steps.pageId}`}>Open the page</Link></div>}
        </div>}
      </form>}
      {err && <ErrorLine>{err}</ErrorLine>}
      {fromAbm && segs.length > 0 && <div className="abmpick">
        <span className="small"><b>1. Which accounts</b></span>
        <span className="tchips">{segs.map((x) => <button key={x.k} type="button" className={`tchip ${seg === x.k ? "on" : ""}`} onClick={() => setSeg(x.k)}>{x.label} <span className="n">{x.ids.length}</span></button>)}</span>
        <span className="small dim">{segAccs.slice(0, 4).map((a) => a.name).join(", ")}{segAccs.length > 4 ? ` +${segAccs.length - 4}` : ""} · <b>2.</b> pick a design below</span>
      </div>}

      <div className="tchips" role="tablist" aria-label="Page type">
        <button className={`tchip ${!dtype ? "on" : ""}`} onClick={() => pickType("")}>All <span className="n">{DESIGNS.length}</span></button>
        {DESIGN_TYPES.map((t) => { const n = DESIGNS.filter((d) => d.type === t.key).length; return n ? <button key={t.key} className={`tchip ${dtype === t.key ? "on" : ""}`} onClick={() => pickType(dtype === t.key ? "" : t.key)}>{t.label} <span className="n">{n}</span></button> : null; })}
      </div>

      {/* Our designs: the top of each page, drawn by the page renderer in its own palette (or your brand's). */}
      <div className="dg5" ref={grid} style={{ ["--k" as string]: k }}>
        {designs.map((d) => (
          <div key={d.key} className={`dcard${sel === d.key ? " on" : ""}`}>
            <button type="button" className="dthumb" onClick={() => setSel(d.key)} onDoubleClick={() => void applyDesign(d)} aria-pressed={sel === d.key} aria-label={`${d.name}: ${designTypeLabel(d.type)}, ${d.hint}`}>
              <iframe src={src(d, true)} title={`${d.name} design`} loading="lazy" tabIndex={-1} aria-hidden style={{ width: TW, height: TH }} />
            </button>
            <a className="dprev" href={src(d, false)} target="_blank" rel="noreferrer" title="See the whole page"><Icon name="eye" size={13} />Preview</a>
            <span className="dn"><b>{d.name}</b><span className="dots">{dots(d).map((c, i) => <i key={i} style={{ background: c }} />)}</span></span>
            <span className="m">{designTypeLabel(d.type)} · {d.hint}</span>
          </div>))}
      </div>

      <div className="dhd"><b>Real pages for ideas</b><span className="small dim">{etype ? typeOf(etype)?.label : "Every type"} · Use this makes that type’s layout in your brand</span></div>
      <div className="gal">
        {shown.map((x) => (
          <div key={x.id} className="gcard">
            <div className="shot">
              <PagePicture src={x.img} alt={`${label(x)}: ${typeOf(x.type)?.label ?? "page"}`} loading="lazy" decoding="async" />
              <div className="over">
                <button className="btn small" onClick={() => setBig(x)}><Icon name="eye" size={13} />Preview</button>
                <button className="btn small" disabled={!!busy} onClick={() => use(x)}>{busy === x.id ? "Making…" : "Use this"}</button>
              </div>
            </div>
            <b>{label(x)}</b><span className="m">{typeOf(x.type)?.label ?? x.type}</span>
          </div>))}
      </div>

      <div className="dbar">
        <span className="dots">{dots(picked).map((c, i) => <i key={i} style={{ background: c }} />)}</span>
        <span><b>{picked.name}</b> <span className="dim">· {designTypeLabel(picked.type)}{brand ? " · your brand colors" : ""}</span></span>
        <a className="btn small ghost" href={src(picked, false)} target="_blank" rel="noreferrer"><Icon name="eye" size={13} />Preview</a>
        <button className="btn primary" disabled={!!busy} onClick={() => void applyDesign(picked)}>{busy === picked.key ? "Making your page…" : `Use ${picked.name}`}</button>
      </div>
      {big && <Big x={big} busy={busy} onUse={() => use(big)} onPick={setBig} onClose={() => setBig(null)} />}
    </div>
  );
}

/** One real page, large: scroll the whole screenshot, use it, see it live, or look at others of its type. */
function Big({ x, busy, onUse, onPick, onClose }: { x: Example; busy: string; onUse: () => void; onPick: (x: Example) => void; onClose: () => void }) {
  const t = typeOf(x.type);
  const more = EXAMPLES.filter((e) => e.type === x.type && e.id !== x.id).slice(0, 4);
  return (
    <Modal wide onClose={onClose}>
      <div className="lpx" style={{ gap: 12 }}>
        <div className="spread" style={{ gap: 10, flexWrap: "wrap" }}>
          <div><b style={{ fontSize: "var(--t-lg)" }}>{label(x)}</b><div className="small dim">{t?.label} · {t?.hint}</div></div>
          <span className="acts">{x.url && <a className="btn" href={x.url} target="_blank" rel="noreferrer"><IExt s={14} />See it live</a>}
            <button className="btn primary" disabled={!!busy} onClick={onUse}>{busy === x.id ? "Making your page…" : "Use this"}</button>
            <button className="btn ghost" onClick={onClose} aria-label="Close"><Icon name="x" size={16} /></button></span>
        </div>
        <div className="lpbig">
          <div className="scroll"><PagePicture src={x.img} alt={`${label(x)}: the whole page`} /></div>
          <aside className="col" style={{ gap: 10 }}>
            <span className="small">Use this makes the {t?.label.toLowerCase() ?? "page"} layout in your brand, with your offer and proof. Not their words or design.</span>
            {more.length > 0 && <><b className="small">More like this</b>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8 }}>{more.map((m) => (
                <button key={m.id} onClick={() => onPick(m)} style={{ border: 0, padding: 0, background: "none", textAlign: "left", cursor: "pointer" }}>
                  <PagePicture src={m.img} alt="" loading="lazy" style={{ width: "100%", height: 120, objectFit: "cover", objectPosition: "top", borderRadius: 8, boxShadow: "var(--ring)", display: "block" }} />
                  <span className="tiny">{label(m)}</span></button>))}</div></>}
          </aside>
        </div>
      </div>
    </Modal>
  );
}
