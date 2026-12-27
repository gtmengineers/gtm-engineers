"use client";
// Ad library: real LinkedIn ads from B2B companies (scripts/ad-library.ts): a rail by category, filters, a masonry
// of the real pictures, and a full-screen view with one main step: Make one like this. Extras: how often the company
// reruns the ad ("Proven" at 10+; LinkedIn shares no results for US ads), our own hook and offer tags, and when we
// first saw it.
import { Suspense, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useRouter, useSearchParams } from "next/navigation";
import { AgentPage } from "@/components/gtm-ui";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import { Empty, PageHeader, Skel } from "@/components/ui";
import { act } from "@/lib/store";
import { swipe } from "@/lib/swipe";
import { fileSrc, GROUP_ORDER, liUrl, mixed, PROVEN, spread, STAGE_HINT, stageOf, STAGES, tagOf, useAdLibrary, type LibAd, type Stage } from "@/lib/ad-library";
import { TAG_HINT, TAG_LABEL, TAGS, type TagKey } from "@/lib/ad-tags";

export default function AdLibraryPage() { return <AgentPage><Suspense><Body /></Suspense></AgentPage>; }

const PAGE = 60;
const SORTS = { mixed: "Mixed", reruns: "Most rerun", company: "Company A–Z" } as const;
const COL_W = 250;
const FORMATS = ["Image", "Video", "Document", "Carousel"] as const;
const rerunHint = "How many separate ads the company runs this creative as. LinkedIn shares no results for US ads, so a creative rerun many times is the best public sign it works.";

function Body() {
  const { lib, loaded } = useAdLibrary(); const router = useRouter(); const q = useSearchParams();
  const group = q.get("group") ?? "all"; const stage = (STAGES as readonly string[]).includes(q.get("stage") ?? "") ? q.get("stage") as Stage : "all";
  const [text, setText] = useState(""); const [company, setCompany] = useState("all"); const [format, setFormat] = useState("all");
  const [pick, setPick] = useState<Partial<Record<TagKey, string>>>({}); const [proven, setProven] = useState(false); const [more, setMore] = useState(false);
  const setTag = (k: TagKey, v: string) => setPick((p) => { const n = { ...p }; if (v === "all" || p[k] === v) delete n[k]; else n[k] = v; return n; });
  const [sort, setSort] = useState<keyof typeof SORTS>("mixed"); const [cols, setCols] = useState(4); const [shownN, setShownN] = useState(PAGE); const [open, setOpen] = useState<string | null>(q.get("ad"));
  const ads = useMemo(() => lib?.ads ?? [], [lib]);
  const inGroup = ads.filter((a) => (group === "all" || a.group === group) && (stage === "all" || stageOf(a) === stage));
  const companies = [...new Set(inGroup.map((a) => a.company))].sort((a, b) => a.localeCompare(b));
  const matching = inGroup.filter((a) => (company === "all" || a.company === company) && (format === "all" || a.format === format)
    && (Object.entries(pick) as [TagKey, string][]).every(([k, v]) => tagOf(a, k) === v) && (!proven || a.runsAs >= PROVEN)
    && (!text || `${a.company} ${a.headline} ${a.copy} ${a.tags?.onImage ?? ""} ${a.tags?.cta ?? a.cta ?? ""}`.toLowerCase().includes(text.toLowerCase())))
  ;
  // Never the same company side by side: a window of two rows. Company A–Z groups them on purpose.
  const gap = cols * 2;
  const shown = useMemo(() => sort === "company" ? [...matching].sort((a, b) => a.company.localeCompare(b.company) || b.runsAs - a.runsAs)
    : sort === "reruns" ? spread([...matching].sort((a, b) => b.runsAs - a.runsAs), gap) : mixed(matching, gap),
    [matching.map((a) => a.id).join(), sort, gap]);  // eslint-disable-line react-hooks/exhaustive-deps
  const filtered = company !== "all" || format !== "all" || Object.keys(pick).length > 0 || proven || !!text;
  const clear = () => { setText(""); setCompany("all"); setFormat("all"); setPick({}); setProven(false); };
  useEffect(() => { setShownN(PAGE); }, [group, stage, text, company, format, pick, proven, sort]);
  const count = (k: TagKey, v: string) => inGroup.filter((a) => tagOf(a, k) === v).length;
  const nav = (g: string, st: string = stage) => { setCompany("all"); const p = new URLSearchParams(); if (g !== "all") p.set("group", g); if (st !== "all") p.set("stage", st); router.replace(p.size ? `/creatives/ad-library?${p}` : "/creatives/ad-library"); };
  const inStage = (st: Stage) => ads.filter((a) => stageOf(a) === st && (group === "all" || a.group === group)).length;
  const at = shown.findIndex((a) => a.id === open); const ad = at >= 0 ? shown[at] : ads.find((a) => a.id === open);
  const nCompanies = new Set(ads.map((a) => a.company)).size;

  return (
    <>
      <PageHeader title="Ad library" sub={loaded && ads.length ? <span title="Real LinkedIn ads from well-known B2B companies, picked from Understory's B2B ad libraries">{ads.length} LinkedIn ads · {nCompanies} B2B companies</span> : undefined}
        actions={<button className="btn primary" onClick={() => router.push("/creatives/ads")}><Icon name="wand" size={14} />Make an ad</button>} />
      <div className="swl">
        <nav className="swfolders" aria-label="Categories">
          <button className={group === "all" && stage === "all" ? "on" : ""} onClick={() => nav("all", "all")}><Icon name="grid" size={14} /><span className="grow">All ads</span><span className="dim">{ads.length || ""}</span></button>
          <a className="swflink" href="/swipe?group=ads" title="Ads you saved, in Swipe files"><Icon name="bookmark" size={14} /><span className="grow">Saved</span><Icon name="chevron" size={12} /></a>
          <div className="swfhead">Funnel stage</div>
          {STAGES.map((st) => <button key={st} className={stage === st ? "on" : ""} title={STAGE_HINT[st]} onClick={() => nav(group, stage === st ? "all" : st)}>
            <span className={`adlstage s-${st.toLowerCase()}`} aria-hidden /><span className="grow">{st}</span><span className="dim">{inStage(st)}</span></button>)}
          <div className="swfhead">Category</div>
          {GROUP_ORDER.filter((g) => ads.some((a) => a.group === g)).map((g) => <button key={g} className={group === g ? "on" : ""} onClick={() => nav(g)}>
            <Icon name="building" size={14} /><span className="grow">{g}</span><span className="dim">{ads.filter((a) => a.group === g).length}</span></button>)}
        </nav>
        <div className="swmain">
          <div className="swbar">
            <div className="swsearch"><Icon name="search" size={14} /><input aria-label="Search ads" placeholder="Search headline, copy, company" value={text} onChange={(e) => setText(e.target.value)} /></div>
            <select className="input swsel" value={company} onChange={(e) => setCompany(e.target.value)} aria-label="Company"><option value="all">Any company</option>{companies.map((c) => <option key={c} value={c}>{c}</option>)}</select>
            <select className="input swsel" value={format} onChange={(e) => setFormat(e.target.value)} aria-label="Format"><option value="all">Any format</option>{FORMATS.map((f) => <option key={f} value={f}>{f}</option>)}</select>
            {/* Search, Company and Format up front; the rest under "More filters". */}
            {!(more || Object.keys(pick).length > 0 || proven) && <button className="btn ghost small" onClick={() => setMore(true)}><Icon name="filter" size={13} />More filters</button>}
            {(more || Object.keys(pick).length > 0 || proven) && (["hook", "offer", "look", "tone"] as const).map((k) => <select key={k} className={`input swsel${pick[k] ? " set" : ""}`} value={pick[k] ?? "all"} onChange={(e) => setTag(k, e.target.value)} aria-label={TAG_LABEL[k]} title={TAG_HINT[k]}>
              <option value="all">Any {TAG_LABEL[k].toLowerCase()}</option>{TAGS[k].filter((v) => count(k, v) > 0).map((v) => <option key={v} value={v}>{v} · {count(k, v)}</option>)}</select>)}
            {(more || Object.keys(pick).length > 0 || proven) && <button className={`btn small${proven ? " on" : ""}`} aria-pressed={proven} onClick={() => setProven(!proven)} title={`Rerun as ${PROVEN}+ ads. ${rerunHint}`}><Icon name="flame" size={13} />Proven</button>}
            {filtered && <button className="btn ghost small" onClick={clear}>Clear</button>}
            <span className="grow" />
            <select className="input swsel" value={sort} onChange={(e) => setSort(e.target.value as keyof typeof SORTS)} aria-label="Sort">{Object.entries(SORTS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
          </div>
          {!loaded ? <div className="swmason">{[220, 300, 180, 260, 240, 200, 280, 190].map((h, n) => <div key={n} className="swm"><Skel h={h} r={10} /><div style={{ padding: 10 }}><Skel w="80%" /><Skel w="50%" h={10} /></div></div>)}</div>
            : !ads.length ? <Empty icon="image" title="The library didn't load" text="Refresh the page to try again." />
            : shown.length === 0 ? <Empty icon="search" title="Nothing matches" text="Try another word or filter." action={<button className="btn" onClick={clear}>Clear filters</button>} />
            : <>
                <Masonry list={shown.slice(0, shownN)} onCols={setCols} render={(a) => <Card key={a.id} a={a} onOpen={() => setOpen(a.id)} onTag={setTag} picked={pick} />} />
                {shown.length > shownN && <div className="row" style={{ justifyContent: "center", margin: "8px 0 24px" }}><button className="btn" onClick={() => setShownN(shownN + PAGE)}>Show {Math.min(PAGE, shown.length - shownN)} more <span className="dim">· {shown.length - shownN} left</span></button></div>}
              </>}
        </div>
      </div>
      {ad && <Lightbox a={ad} pos={at >= 0 ? { n: at + 1, of: shown.length } : null} onClose={() => setOpen(null)} onStep={(d) => { const n = shown[at + d]; if (n) { setOpen(n.id); if (at + d >= shownN) setShownN(shownN + PAGE); } }} />}
    </>
  );
}

/** Columns laid out here (not by CSS columns, which fill top to bottom): each card goes to the shortest column in list
 * order, so neighbors on screen are neighbors in the list, and the list keeps companies apart. */
function Masonry({ list, render, onCols }: { list: LibAd[]; render: (a: LibAd) => ReactNode; onCols: (n: number) => void }) {
  const box = useRef<HTMLDivElement>(null); const [w, setW] = useState(0);
  useLayoutEffect(() => {
    const el = box.current; if (!el) return;
    const ro = new ResizeObserver(() => setW(el.clientWidth)); ro.observe(el); setW(el.clientWidth); return () => ro.disconnect();
  }, []);
  const n = Math.max(1, Math.floor((w + 14) / (COL_W + 14)));
  useEffect(() => { if (w) onCols(n); }, [n, w, onCols]);
  const colW = w ? (w - 14 * (n - 1)) / n : COL_W;
  const cols: LibAd[][] = Array.from({ length: n }, () => []); const hs = new Array(n).fill(0) as number[];
  for (const a of list) {
    const ratio = a.w && a.h ? Math.max(0.5, Math.min(2.2, a.w / a.h)) : 1;
    const i = hs.indexOf(Math.min(...hs)); cols[i]!.push(a); hs[i]! += Math.min(520, colW / ratio) + 96;
  }
  return <div ref={box} className="adlmason">{cols.map((c, i) => <div key={i} className="adlcol">{c.map(render)}</div>)}</div>;
}

const title = (a: LibAd) => a.headline || a.copy || `${a.company} ${a.format.toLowerCase()} ad`;

function Card({ a, onOpen, onTag, picked }: { a: LibAd; onOpen: () => void; onTag: (k: TagKey, v: string) => void; picked: Partial<Record<TagKey, string>> }) {
  const ratio = a.w && a.h ? Math.max(0.5, Math.min(2.2, a.w / a.h)) : 1;
  return (
    <div className="swm">
      <button className="swmhit" onClick={onOpen} title={title(a)} aria-label={`Open ${a.company} ad: ${title(a)}`}>
        <span className="swmimg adlimg" style={{ aspectRatio: String(ratio) }}>
          {a.video ? <video src={fileSrc(a.video)} poster={a.pic ? fileSrc(a.pic) : undefined} muted loop playsInline preload="none" onMouseEnter={(e) => void e.currentTarget.play().catch(() => {})} onMouseLeave={(e) => e.currentTarget.pause()} />
            : a.pic ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(a.pic)} alt="" loading="lazy" /> : <span className="adlnopic"><Favicon domain={a.domain} size={28} /></span>}
          {a.format === "Video" && <span className="adlplay" aria-hidden title={a.video ? "Hover to play" : undefined}><Icon name="play" size={18} /></span>}
          {a.runsAs >= PROVEN && <span className="adlproven" title={rerunHint}><Icon name="flame" size={11} />Proven</span>}
        </span>
        <span className="swmbody">
          <span className="swmsrc"><Favicon domain={a.domain} size={14} /><span className="grow">{a.company}</span><span className="dim" title={rerunHint}>{a.runsAs > 1 ? `${a.runsAs} ads` : a.format}</span></span>
          {(a.headline || a.copy) && <span className="swtitle">{title(a)}</span>}
        </span>
      </button>
      {<span className="swtags">
        <span className={`adltag adlst s-${stageOf(a).toLowerCase()}`} title={STAGE_HINT[stageOf(a)]}>{stageOf(a)}</span>
        {/* At most 2 tags per card (stage + offer); the hook and look are on hover. */}
        {(() => { const k = "offer" as const; const v = tagOf(a, k); const rest = (["hook", "look"] as const).map((x) => { const t = tagOf(a, x); return t && t !== "None" ? `${TAG_LABEL[x]}: ${t}` : ""; }).filter(Boolean).join(" · ");
          return v && v !== "None" ? <button key={k} className={picked[k] === v ? "on" : ""} onClick={() => onTag(k, v)} title={`${TAG_LABEL[k]} · ${picked[k] === v ? "click to clear" : "show every ad like this"}${rest ? `\n${rest}` : ""}`}>{v}</button> : null; })()}
      </span>}
    </div>
  );
}

function Lightbox({ a, pos, onClose, onStep }: { a: LibAd; pos: { n: number; of: number } | null; onClose: () => void; onStep: (d: number) => void }) {
  const router = useRouter(); const [el, setEl] = useState<HTMLElement | null>(null); const [saved, setSaved] = useState(false);
  useEffect(() => { setEl(document.body); }, []);
  useEffect(() => { setSaved(false); }, [a.id]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); else if (e.key === "ArrowRight") onStep(1); else if (e.key === "ArrowLeft") onStep(-1); };
    addEventListener("keydown", k); return () => removeEventListener("keydown", k);
  }, [onClose, onStep]);
  const save = () => {
    try {
      swipe.save({ url: liUrl(a.id), type: "ad", title: title(a), text: a.copy || undefined, image: a.pic ? `${location.origin}${fileSrc(a.pic)}` : undefined, folder: "Ad library", tags: [stageOf(a), tagOf(a, "hook"), tagOf(a, "look"), tagOf(a, "offer"), "LinkedIn"].filter((t) => t && t !== "None"), auto: true, source: "app" });
      setSaved(true); act.notify("Saved to swipe files · Ad library board", "/swipe");
    } catch (e) { act.notify(e instanceof Error ? e.message : "Couldn't save it"); }
  };
  if (!el) return null;
  return createPortal(
    <div className="swlb" role="dialog" aria-modal="true" aria-label={title(a)}>
      <div className="swlbstage" onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
        {a.video ? <video key={a.id} className="adlvideo" src={fileSrc(a.video)} poster={a.pic ? fileSrc(a.pic) : undefined} controls autoPlay playsInline />
          : a.pic ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(a.pic)} alt={title(a)} /> : <div className="swlbtext"><b>{title(a)}</b></div>}
        {pos && pos.n > 1 && <button className="swlbnav prev" onClick={() => onStep(-1)} aria-label="Previous"><Icon name="chevron" size={18} /></button>}
        {pos && pos.n < pos.of && <button className="swlbnav next" onClick={() => onStep(1)} aria-label="Next"><Icon name="chevron" size={18} /></button>}
      </div>
      <aside className="swlbside">
        <div className="spread"><span className="tiny dim row" style={{ gap: 6 }}><Icon name={a.format === "Video" ? "video" : "image"} size={12} />LinkedIn · {a.format}{pos ? ` · ${pos.n} of ${pos.of}` : ""}</span>
          <button className="btn ghost small" onClick={onClose} aria-label="Close"><Icon name="x" size={14} /></button></div>
        <span className="row small" style={{ gap: 8 }}><Favicon domain={a.domain} size={18} /><b>{a.company}</b><span className="dim">· {a.group}</span></span>
        {a.headline && <h2 className="swdtitle">{a.headline}</h2>}
        {a.copy && <p className="small swquote">{a.copy}</p>}
        {a.cta && <span className="tiny dim">Button: <b style={{ color: "var(--ink)" }}>{a.cta}</b></span>}
        <div className="adlfacts">
          <span title={rerunHint}><b>{a.runsAs}</b> {a.runsAs === 1 ? "ad" : "ads"} {a.runsAs >= PROVEN && <span className="adlproven inline"><Icon name="flame" size={11} />Proven</span>}</span>
          <span title="When we first saw it running"><b>First seen</b> {new Date(a.firstSeen).toLocaleDateString("en-US", { day: "numeric", month: "short", year: "numeric" })}</span>
        </div>
        {<div className="swlbtags"><span className={`swchip adlst s-${stageOf(a).toLowerCase()}`} title={STAGE_HINT[stageOf(a)]}>{stageOf(a)}</span>{(["hook", "offer", "look", "tone"] as const).map((k) => { const v = tagOf(a, k); return v && v !== "None" ? <span key={k} className="swchip" title={TAG_LABEL[k]}>{v}</span> : null; })}</div>}
        {a.tags?.cta && <span className="tiny dim">On the ad: <b style={{ color: "var(--ink)" }}>{a.tags.cta}</b></span>}
        <div className="col" style={{ gap: 8 }}>
          <button className="btn primary swmainbtn" onClick={() => router.push(`/creatives/ads?ref=${a.id}`)} title="Opens Make an ad with this as the reference for layout and feel; your words, your brand"><Icon name="wand" size={14} />Make one like this</button>
          <div className="swalt">
            <button className="linklike" onClick={save} disabled={saved}>{saved ? "Saved to swipe files" : "Save to swipe files"}</button>
            <a className="linklike" href={liUrl(a.id)} target="_blank" rel="noopener noreferrer">Open on LinkedIn <Icon name="out" size={11} /></a>
          </div>
        </div>
        <a className="tiny dim" href={a.source} target="_blank" rel="noopener noreferrer" style={{ marginTop: "auto" }}>Picked by Understory <Icon name="out" size={10} /></a>
      </aside>
    </div>, el);
}
