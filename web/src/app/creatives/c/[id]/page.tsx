"use client";
// Creative editor: the canvas in the middle (size and slide switchers, ask for changes in plain words), a slim right
// panel with words, picture, checks, sizes, brand, versions. Fonts, colors and logo come from Brand and can't be
// changed here.
import Link from "next/link";
import { useParams } from "next/navigation";
import { useRef, useState } from "react";
import { AgentPage, ALL_SIZES, CreativeArt, PostStatus, SIZES, Scene, creativeChecks, downloadPng } from "@/components/gtm-ui";
import { Empty, PageHeader, Status } from "@/components/ui";
import { gtm, useGtm, type SizeId } from "@/lib/gtm";
import { useStore } from "@/lib/store";
import { UsedFacts } from "@/components/used-facts";

export default function Editor() {
  const g = useGtm(); const s = useStore(); const { id } = useParams<{ id: string }>();
  const c = g.creatives.items.find((x) => x.id === id); const brand = g.creatives.brand;
  const [size, setSize] = useState<SizeId | null>(null); const [ask, setAsk] = useState(""); const [slide, setSlide] = useState(0);
  const ref = useRef<SVGSVGElement>(null);
  if (!c || !brand) return <AgentPage><Empty icon="image" title="Not found" action={<Link className="btn small" href="/creatives/sets">Creative sets</Link>} /></AgentPage>;
  const cur = size && c.sizes.includes(size) ? size : c.sizes[0] ?? "meta-4x5";
  const competitors = s.competitors.filter((x) => x.on).map((x) => x.domain.replace(/\..*$/, "").toLowerCase());
  const checks = creativeChecks(c, cur, brand, competitors); const bad = c.sizes.flatMap((z) => creativeChecks(c, z, brand, competitors).filter((k) => !k.ok));
  const back = c.forKind === "post" ? `/social/write?id=${c.forId}` : c.forKind === "issue" ? `/newsletter/i/${c.forId}` : "/creatives/sets";
  const available = c.slides ? (["carousel"] as SizeId[]) : ALL_SIZES.filter((z) => z !== "carousel");
  // The back link names what this creative belongs to.
  const owner = c.forKind === "post" ? g.social.posts.find((p) => p.id === c.forId)?.title : c.forKind === "issue" ? (g.newsletter.issues.find((i: any) => i.id === c.forId) as any)?.subject : undefined;
  const backLabel = c.forKind === "post" ? `Post: ${owner ?? "LinkedIn post"}` : c.forKind === "issue" ? `Issue: ${owner ?? "newsletter"}` : (g.creatives.campaigns.find((k) => k.creativeIds.includes(c.id))?.title ?? "Creative sets");
  const field = (label: string, key: "headline" | "sub" | "cta" | "legal", placeholder?: string) => <div className="prop"><span>{label}</span><input className="input" aria-label={label} placeholder={placeholder} value={c[key] ?? ""} onChange={(e) => gtm.editCreative(c.id, { [key]: e.target.value })} /></div>;
  return (
    <AgentPage>
      <PageHeader back={[back, backLabel]} title={c.title}
        sub={<span className="row" style={{ gap: 12 }}><PostStatus s={c.state} /><span>{c.sizes.length} size{c.sizes.length > 1 ? "s" : ""}</span>{c.forKind && <span title={`Approved together with the ${c.forKind}`}>With the {c.forKind}</span>}</span>}
        actions={<>
          <button className="btn ghost" title="Download this size as a PNG" onClick={() => downloadPng(ref.current, `${c.title.replace(/\W+/g, "-")}-${cur}`, SIZES[cur].w, SIZES[cur].h)}>Download</button>
          <button className="btn primary" disabled={c.state === "approved" || bad.length > 0} title={bad.length ? "Fix the red checks first" : c.forKind ? `Approves this image; the ${c.forKind} is still approved on its own` : ""} onClick={() => gtm.approveCreative(c.id)}>{c.state === "approved" ? "Approved" : "Approve"}</button>
        </>} />
      <div className="ed">
        <div className="edmain">
          {c.sizes.length > 1 && <div className="chips">{c.sizes.map((z) => <button key={z} className={cur === z ? "on" : ""} onClick={() => setSize(z)}>{SIZES[z].where} {SIZES[z].label.split(" · ")[0]}</button>)}</div>}
          <div className="edcanvas" title="Picture is a stand-in in your colors until the image service is connected">
            <CreativeArt c={c} size={cur} brand={brand} width={Math.min(520, (SIZES[cur].w / SIZES[cur].h) * 560)} svgRef={ref} slide={c.slides ? slide : undefined} />
            {c.slides && <div className="chips">{[0, ...c.slides.map((_, i) => i + 1)].map((n) => <button key={n} className={slide === n ? "on" : ""} onClick={() => setSlide(n)}>{n === 0 ? "Cover" : n}</button>)}</div>}
          </div>
          <div className="row"><input aria-label="Ask for a change, e.g. darker background" className="input grow" placeholder="Ask for a change" value={ask} onChange={(e) => setAsk(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && ask.trim()) { gtm.plainEdit(c.id, ask); setAsk(""); } }} /><button className="btn" disabled={!ask.trim()} onClick={() => { gtm.plainEdit(c.id, ask); setAsk(""); }}>Change it</button></div>
        </div>

        <aside className="edside">
          <div className="edgrp">
            <h2>Words</h2>
            {field("Headline", "headline")}{field("Sub-line", "sub")}{field("Button", "cta")}{field("Small print", "legal", "Optional")}
            {c.facts && <span><UsedFacts ids={c.facts} down end /></span>}
            {c.slides && <>{c.slides.map((t, i) => <div key={i} className="prop"><span>Slide {i + 1}</span><input aria-label={`Slide ${i + 1}`} className="input" value={t} onChange={(e) => gtm.editCreative(c.id, { slides: c.slides!.map((x, j) => (j === i ? e.target.value : x)) })} /></div>)}<button className="btn small ghost" style={{ alignSelf: "flex-start" }} onClick={() => gtm.editCreative(c.id, { slides: [...c.slides!, "New slide"] })}>Add slide</button></>}
          </div>
          <div className="edgrp">
            <h2>Picture</h2>
            <div className="thumbs">{c.pictures.map((n) => <button key={n} className={c.picture === n && !c.dark ? "on" : ""} onClick={() => gtm.editCreative(c.id, { picture: n, dark: false })}><svg viewBox="0 0 100 100" width={44} height={44}><SceneThumb n={n} /></svg></button>)}<button className={`navy ${c.dark ? "on" : ""}`} title="Plain background in your main brand color" aria-label="Plain brand background" onClick={() => gtm.editCreative(c.id, { dark: !c.dark })}><span className="swatch" style={{ background: brand.colors[0], width: 44, height: 44, display: "block", borderRadius: 6 }} /></button></div>
            <div className="row" style={{ gap: 8 }}><button className="btn small" onClick={() => gtm.newPictures(c.id)}>New pictures</button><button className="btn small" onClick={() => gtm.fixLayout(c.id)}>Fix layout</button></div>
          </div>
          <div className="edgrp">
            <h2>Checks · {SIZES[cur].where}</h2>
            {checks.map((k) => <span key={k.label} className="check" title={k.why}><Status tone={k.ok ? "good" : "bad"}>{k.label}</Status></span>)}
          </div>
          <div className="edgrp">
            <div className="spread"><h2 style={{ margin: 0, fontSize: "var(--t-sm)", fontWeight: 500, color: "var(--dim)" }}>Sizes</h2>{!c.slides && <button className="btn small ghost" onClick={() => gtm.allSizes(c.id, available)}>Make all sizes</button>}</div>
            {available.map((z) => { const ok = creativeChecks(c, z, brand, competitors).every((k) => k.ok); const on = c.sizes.includes(z); return <label key={z} className="check" title={SIZES[z].label}><span className="row" style={{ gap: 8 }}><input type="checkbox" checked={on} disabled={c.sizes.length === 1 && c.sizes[0] === z} onChange={() => gtm.toggleSize(c.id, z)} />{SIZES[z].where} <span className="dim">{SIZES[z].label.split(" · ")[0]}</span></span>{on && <Status tone={ok ? "good" : "bad"}>{ok ? "OK" : "Check"}</Status>}</label>; })}
          </div>
          <div className="edgrp">
            <h2>Brand</h2>
            <div className="row" style={{ gap: 8 }} title="Locked: change it in Brand">{brand.colors.map((col) => <span key={col} className="swatch" style={{ background: col, width: 18, height: 18 }} />)}<span className="tiny dim">{brand.fonts.head}</span><span className="grow" /><Link className="tiny dim" href="/company/brand">Edit</Link></div>
          </div>
          {c.versions.length > 1 && <div className="edgrp"><h2>Versions</h2>{c.versions.slice(-4).reverse().map((v, i) => <button key={i} className="linkbtn tiny" style={{ textAlign: "left" }} title="Restore this headline" onClick={() => gtm.editCreative(c.id, { headline: v.headline })}>{v.at} · {v.headline}</button>)}</div>}
        </aside>
      </div>
    </AgentPage>
  );
}

function SceneThumb({ n }: { n: number }) {
  const g = useGtm();
  return <Scene n={n} w={100} h={100} brand={g.creatives.brand!} />;
}
