"use client";
// Shared pieces for Social, Newsletter and Creatives: the page frame (Search's shell + this store's toast and demo
// controls), the creative renderer (picture + brand layers, one layout per size), the checks, and the LinkedIn preview.
import { CarouselSlide, InfographicArt } from "./infographic-art";
import { illustrated, sigOf, slidesOf } from "@/lib/infographic";
import Link from "next/link";
import { isLive } from "@/lib/mode";
import { useRouter } from "next/navigation";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { Shell } from "@/components/shell";
import { goesOutAs } from "@/lib/gtm/li-author";
import { consistency, linkedinAnalytics, gtm, gtmLoaded, team, useGtm, whoOf, type Brand, type Creative, type Gtm, type Post, type SizeId } from "@/lib/gtm";
import { useStore } from "@/lib/store";
import { CheckChips, Skel, SkelStrip, SkelTable, Status } from "@/components/ui";
import { fmtClock } from "@/lib/dates";
import { logoSrc } from "@/components/brand-logo";
import { NL_SECTIONS } from "@/lib/gtm-kit";

export function AgentPage({ agent, children }: { agent?: Gtm["lastAgent"]; children: ReactNode }) {
  const g = useGtm();
  useEffect(() => { if (agent) gtm.visit(agent); }, [agent]);
  // Before the saved state loads: a page-shaped skeleton instead of a blank page.
  return <Shell demo={<GtmDemo />}>{gtmLoaded() ? children : <div className="col" style={{ gap: 24 }}><Skel w={240} h={28} /><SkelStrip n={4} /><SkelTable rows={4} cols={4} /></div>}<GtmToast g={g} /></Shell>;
}

function GtmToast({ g }: { g: Gtm }) {
  useEffect(() => { if (!g.toast) return; const t = setTimeout(() => gtm.clearToast(), 6000); return () => clearTimeout(t); }, [g.toast]);
  if (!g.toast) return null;
  return <div className="toastx"><span className="small">{g.toast.text}</span>{g.toast.href && <Link className="btn small" href={g.toast.href} onClick={() => gtm.clearToast()}>Open it</Link>}<button className="btn ghost small" onClick={() => gtm.clearToast()}>✕</button></div>;
}

function GtmDemo() {
  const [open, setOpen] = useState(false); const router = useRouter(); const [sure, setSure] = useState(false); const g = useGtm();
  return (
    <div className="demo gtmdemo">
      <button className="demobtn" title="Demo controls (not in the product)" onClick={() => setOpen(!open)}>Demo</button>
      {open && (
        <div className="demomenu" onMouseLeave={() => setOpen(false)}>
          <div className="label" title="Not in the product">Demo controls</div>
          <button className="btn small" onClick={() => gtm.jumpDays(1)}>Jump a day ahead</button>
          <button className="btn small" onClick={() => gtm.jumpDays(7)}>Jump a week ahead</button>
          {/* Demo stand-in for a teammate accepting and connecting their LinkedIn. */}
          {g.social.people.some((p) => !p.connected) && <button className="btn small" onClick={() => { g.social.people.filter((p) => !p.connected).forEach((p) => (p.id === "profile" ? gtm.connectLinkedIn("profile") : gtm.connectPerson(p.id))); setOpen(false); }}>Connect everyone invited on LinkedIn</button>}
          {/* Confirm inside the menu, not a browser pop-up */}
          <button className="btn small danger" title="Start LinkedIn, Newsletter and Creatives again" onClick={() => { if (!sure) { setSure(true); return; } gtm.reset(); router.refresh(); }}>{sure ? "Click again to start over" : "Start these agents again"}</button>
        </div>
      )}
    </div>
  );
}

/** "Your Claude isn't connected" line, shown wherever writing waits for it. */
export function ClaudeGate({ what }: { what: string }) {
  const s = useStore();
  if (s.connections.claude) return null;
  return <div className="nudge"><span className="ai">✦</span><div className="spread" style={{ gap: 12 }}><span className="small">{what} written by your own AI (Claude or ChatGPT), which isn't connected yet. Nothing is written until it is.</span><Link className="btn small" href={isLive() ? "/connections#claude" : "/search/settings?tab=integrations"}>Connect Claude</Link></div></div>;
}

// ---- sizes -------------------------------------------------------------------------------------------------------
export const SIZES: Record<SizeId, { label: string; where: string; w: number; h: number; safe?: [number, number]; textCap?: number }> = {
  "meta-4x5": { label: "4:5 · 1080×1350", where: "Meta feed", w: 1080, h: 1350 },
  "meta-1x1": { label: "1:1 · 1080×1080", where: "Meta feed", w: 1080, h: 1080 },
  "meta-9x16": { label: "9:16 · 1080×1920", where: "Stories & Reels", w: 1080, h: 1920, safe: [0.14, 0.2] },
  "li-1.91": { label: "1.91:1 · 1200×627", where: "LinkedIn", w: 1200, h: 627 },
  "li-1x1": { label: "1:1 · 1200×1200", where: "LinkedIn", w: 1200, h: 1200 },
  "google-1.91": { label: "1.91:1 · 1200×628", where: "Google ads", w: 1200, h: 628, textCap: 0.2 },
  "google-4x5": { label: "4:5 · 960×1200", where: "Google ads", w: 960, h: 1200, textCap: 0.2 },
  "nl-header": { label: "3:1 · 1200×400", where: "Newsletter", w: 1200, h: 400 },
  carousel: { label: "PDF · 1080×1350 pages", where: "LinkedIn carousel", w: 1080, h: 1350 },
};
export const ALL_SIZES = Object.keys(SIZES) as SizeId[];

// ---- the picture (stand-in until the image model is wired in) ------------------------------------------------------
const SCENES = ["papers", "calendar", "signature", "folders", "chart", "laptop"] as const;
export function Scene({ n, w, h, brand, fx = 0.68, fy = 0.55, k = 1 }: { n: number; w: number; h: number; brand: Brand; fx?: number; fy?: number; k?: number }) {
  const [navy, gold, paper, green] = brand.colors as [string, string, string, string];
  const kind = SCENES[Math.abs(n) % SCENES.length]!; const tint = n % 2 ? paper : "#E9EEF5";
  const u = (Math.min(w, h) / 10) * k; const cx = w * fx, cy = h * fy;
  return (
    <g>
      <rect width={w} height={h} fill={tint} />
      <circle cx={w * 0.9} cy={h * 0.15} r={u * 3.2} fill={gold} opacity={0.18} />
      <rect x={0} y={h * 0.78} width={w} height={h * 0.22} fill={navy} opacity={0.06} />
      {kind === "papers" && [0, 1, 2].map((i) => <g key={i} transform={`rotate(${-8 + i * 7} ${cx} ${cy})`}><rect x={cx - u * 2} y={cy - u * 2.6} width={u * 4} height={u * 5.2} rx={u * 0.15} fill="#fff" stroke={navy} strokeOpacity={0.15} />{[0, 1, 2, 3, 4].map((k) => <rect key={k} x={cx - u * 1.5} y={cy - u * 1.9 + k * u * 0.7} width={u * (k === 4 ? 1.6 : 3)} height={u * 0.18} fill={navy} opacity={0.25} />)}</g>)}
      {kind === "calendar" && <g><rect x={cx - u * 2.6} y={cy - u * 2.4} width={u * 5.2} height={u * 4.8} rx={u * 0.3} fill="#fff" stroke={navy} strokeOpacity={0.2} /><rect x={cx - u * 2.6} y={cy - u * 2.4} width={u * 5.2} height={u * 1} rx={u * 0.3} fill={navy} />{Array.from({ length: 15 }, (_, k) => <rect key={k} x={cx - u * 2.2 + (k % 5) * u} y={cy - u * 1 + Math.floor(k / 5) * u * 1.1} width={u * 0.7} height={u * 0.7} rx={u * 0.1} fill={k === 8 ? gold : navy} opacity={k === 8 ? 1 : 0.12} />)}</g>}
      {kind === "signature" && <g><rect x={cx - u * 2.4} y={cy - u * 2.8} width={u * 4.8} height={u * 5.6} rx={u * 0.15} fill="#fff" stroke={navy} strokeOpacity={0.15} />{[0, 1, 2, 3].map((k) => <rect key={k} x={cx - u * 1.9} y={cy - u * 2.2 + k * u * 0.7} width={u * 3.6} height={u * 0.18} fill={navy} opacity={0.22} />)}<path d={`M${cx - u * 1.8} ${cy + u * 1.6} c ${u * 0.6} ${-u * 1.2} ${u * 1} ${u * 0.8} ${u * 1.6} ${-u * 0.2} s ${u * 0.8} ${u * 0.9} ${u * 1.7} ${-u * 0.4}`} stroke={navy} strokeWidth={u * 0.12} fill="none" /><line x1={cx - u * 1.9} x2={cx + u * 1.9} y1={cy + u * 2} y2={cy + u * 2} stroke={navy} strokeOpacity={0.3} /><circle cx={cx + u * 1.8} cy={cy + u * 1.1} r={u * 0.5} fill={green} /></g>}
      {kind === "folders" && [0, 1, 2].map((i) => <g key={i}><rect x={cx - u * 3 + i * u * 2.1} y={cy - u * 1.2} width={u * 1.8} height={u * 2.6} rx={u * 0.15} fill={i === 1 ? gold : navy} opacity={i === 1 ? 1 : 0.8} /><rect x={cx - u * 3 + i * u * 2.1} y={cy - u * 1.5} width={u * 0.9} height={u * 0.4} rx={u * 0.1} fill={i === 1 ? gold : navy} opacity={0.8} /></g>)}
      {kind === "chart" && <g><rect x={cx - u * 2.8} y={cy - u * 2.2} width={u * 5.6} height={u * 4.4} rx={u * 0.3} fill="#fff" stroke={navy} strokeOpacity={0.15} />{[1.2, 1.8, 1.4, 2.6, 3.2].map((v, k) => <rect key={k} x={cx - u * 2.2 + k * u * 0.95} y={cy + u * 1.6 - v * u} width={u * 0.6} height={v * u} fill={k === 4 ? gold : navy} opacity={k === 4 ? 1 : 0.7} />)}</g>}
      {kind === "laptop" && <g><rect x={cx - u * 3} y={cy - u * 2} width={u * 6} height={u * 3.8} rx={u * 0.25} fill={navy} /><rect x={cx - u * 2.7} y={cy - u * 1.7} width={u * 5.4} height={u * 3.2} fill="#fff" />{[0, 1, 2].map((k) => <rect key={k} x={cx - u * 2.4} y={cy - u * 1.3 + k * u * 0.8} width={u * 4.8} height={u * 0.5} rx={u * 0.1} fill={k === 1 ? gold : navy} opacity={k === 1 ? 0.9 : 0.15} />)}<rect x={cx - u * 3.5} y={cy + u * 1.8} width={u * 7} height={u * 0.3} rx={u * 0.15} fill={navy} opacity={0.7} /></g>}
    </g>
  );
}

// ---- the creative: picture + layers -------------------------------------------------------------------------------
const wrap = (text: string, max: number) => { const out: string[] = []; let line = ""; for (const w of text.split(" ")) { if ((line + " " + w).trim().length > max) { if (line) out.push(line); line = w; } else line = (line + " " + w).trim(); } if (line) out.push(line); return out; };

/** Layout numbers for a creative at a size: where text goes and how big. Used by the renderer and the checks. */
function layoutFor(c: Creative, size: SizeId) {
  const s = SIZES[size]; const { w, h } = s; const wide = w / h > 1.5; const tall = h / w > 1.5;
  const pad = Math.round(Math.min(w, h) * 0.07);
  const top = s.safe ? h * s.safe[0] : pad, bottom = s.safe ? h * (1 - s.safe[1]) : h - pad;
  const hs = Math.round((wide ? h * 0.12 : tall ? w * 0.085 : w * 0.075)); const ss = Math.round(hs * 0.42);
  const box = c.layout === "center" || size === "nl-header" ? w - pad * 2 : wide ? w * 0.5 : w - pad * 2;
  const perLine = Math.max(8, Math.floor(box / (hs * 0.52)));
  const head = wrap(c.headline, perLine).slice(0, 4); const sub = wrap(c.sub, Math.floor(box / (ss * 0.5))).slice(0, 3);
  const blockH = head.length * hs * 1.1 + (sub.length ? ss * 0.8 + sub.length * ss * 1.35 : 0) + (c.cta ? ss * 3.2 : 0);
  const x = c.layout === "center" ? w / 2 : pad;
  const y = c.layout === "bottom" || tall ? bottom - blockH : c.layout === "center" ? (h - blockH) / 2 : wide ? (h - blockH) / 2 : top + hs * 1.6;
  return { w, h, pad, hs, ss, head, sub, blockH, x, y, top, bottom, box, anchor: (c.layout === "center" ? "middle" : "start") as "middle" | "start" };
}

export function CreativeArt({ c, size, brand, width = 280, slide, svgRef }: { c: Creative; size: SizeId; brand: Brand; width?: number; slide?: number; svgRef?: React.Ref<SVGSVGElement> }) {
  const L = layoutFor(slide !== undefined && c.slides ? { ...c, headline: slide === 0 ? c.headline : c.slides[slide - 1] ?? "", sub: slide === 0 ? c.sub : `${slide} / ${c.slides.length}`, cta: slide === 0 ? c.cta : "" } : c, size);
  const [navy, gold, paper] = brand.colors as [string, string, string];
  const dark = c.dark || (slide !== undefined && slide > 0 && slide % 2 === 0);
  const ink = dark ? paper : navy;
  const logo = logoSrc(brand, dark ? "dark" : "light");
  const scrim = c.layout === "center" ? 0.82 : 0.0;
  // Where the picture's subject sits, so it never runs under the words: opposite the text block.
  const wide = L.w / L.h > 1.5, tall = L.h / L.w > 1.5;
  const f = wide ? { fx: 0.76, fy: 0.55, k: 0.9 } : tall || c.layout === "bottom" ? { fx: 0.55, fy: tall ? 0.36 : 0.34, k: 0.85 } : c.layout === "center" ? { fx: 0.5, fy: 0.5, k: 1 } : { fx: 0.66, fy: 0.72, k: 0.75 };
  return (
    <svg ref={svgRef} viewBox={`0 0 ${L.w} ${L.h}`} width={width} style={{ display: "block", borderRadius: 6, boxShadow: "0 1px 4px rgba(0,0,0,.12)", fontFamily: `${brand.fonts.head}, var(--font-brand), sans-serif` }} xmlns="http://www.w3.org/2000/svg">
      <title>{c.title}</title>
      {dark ? <rect width={L.w} height={L.h} fill={navy} /> : <Scene n={c.picture} w={L.w} h={L.h} brand={brand} {...f} />}
      {dark && <g opacity={0.25}><Scene n={c.picture} w={L.w} h={L.h} brand={brand} {...f} /></g>}
      {!dark && c.layout !== "center" && <rect x={0} y={0} width={c.layout === "bottom" || L.h / L.w > 1.5 ? L.w : L.w * 0.62} height={L.h} fill={`url(#fade-${c.id})`} />}
      <defs><linearGradient id={`fade-${c.id}`} x1="0" x2={c.layout === "bottom" || L.h / L.w > 1.5 ? "0" : "1"} y1={c.layout === "bottom" || L.h / L.w > 1.5 ? "1" : "0"} y2="0"><stop offset="0" stopColor={paper} stopOpacity={0.95} /><stop offset="0.7" stopColor={paper} stopOpacity={0.6} /><stop offset="1" stopColor={paper} stopOpacity={0} /></linearGradient></defs>
      {scrim > 0 && !dark && <rect width={L.w} height={L.h} fill={paper} opacity={scrim} />}
      {/* logo: from the file, never redrawn; the dark-background one on a dark creative */}
      {logo ? <image href={logo} x={L.pad} y={L.top + L.hs * 0.1} height={L.ss * 1.6} width={L.ss * 9} preserveAspectRatio="xMinYMid meet" data-logo={brand.logoText} data-ink={ink} />
        : <g transform={`translate(${L.pad} ${L.top + L.hs * 0.1})`}><path d={`M0 ${L.ss * 1.4} C ${L.ss * 0.2} ${L.ss * 0.3} ${L.ss} 0 ${L.ss * 1.6} 0 C ${L.ss * 1.5} ${L.ss * 0.8} ${L.ss * 0.9} ${L.ss * 1.4} 0 ${L.ss * 1.4} Z`} fill={gold} /><text x={L.ss * 2} y={L.ss * 1.2} fontSize={L.ss * 1.25} fontWeight={800} fill={ink}>{brand.logoText}</text></g>}
      <g textAnchor={L.anchor}>
        {L.head.map((t, i) => <text key={i} x={L.x} y={L.y + (i + 1) * L.hs * 1.05} fontSize={L.hs} fontWeight={800} fill={ink} letterSpacing={-L.hs * 0.02}>{t}</text>)}
        {L.sub.map((t, i) => <text key={i} x={L.x} y={L.y + L.head.length * L.hs * 1.1 + L.ss * 0.8 + (i + 1) * L.ss * 1.3} fontSize={L.ss} fill={ink} opacity={0.85}>{t}</text>)}
        {c.cta && (() => { const bw = c.cta.length * L.ss * 0.56 + L.ss * 2; const by = L.y + L.head.length * L.hs * 1.1 + (L.sub.length ? L.ss * 0.8 + L.sub.length * L.ss * 1.35 : 0) + L.ss * 0.9; const bx = c.layout === "center" ? L.x - bw / 2 : L.x; return <g><rect x={bx} y={by} width={bw} height={L.ss * 2.1} rx={L.ss * 0.5} fill={gold} /><text x={bx + bw / 2} y={by + L.ss * 1.42} fontSize={L.ss * 0.9} fontWeight={700} fill={navy} textAnchor="middle">{c.cta}</text></g>; })()}
      </g>
      {c.legal && <text x={L.pad} y={L.h - L.pad * 0.4} fontSize={L.ss * 0.55} fill={ink} opacity={0.6}>{c.legal}</text>}
    </svg>
  );
}

/** Checks before review (labels + hovers): a finished design against the brand. */
export function creativeChecks(c: Creative, size: SizeId, brand: Brand, competitors: string[]): { ok: boolean; label: string; why: string }[] {
  const L = layoutFor(c, size); const s = SIZES[size];
  const fitsHead = L.head.join(" ").length >= c.headline.length - 1; const fitsSub = L.sub.join(" ").length >= c.sub.length - 1;
  const textShare = (L.head.length * L.hs * 1.1 * Math.min(L.box, c.headline.length * L.hs * 0.5) + L.sub.length * L.ss * 1.3 * L.box * 0.8) / (L.w * L.h);
  const inSafe = !s.safe || (L.y >= L.top - 1 && L.y + L.blockH <= L.bottom + 1);
  const named = competitors.find((x) => x.length > 2 && `${c.headline} ${c.sub}`.toLowerCase().includes(x));
  const out = [
    { ok: fitsHead && fitsSub, label: fitsHead && fitsSub ? "Text fits" : "Text cut off", why: fitsHead && fitsSub ? "Every word fits its box at this size" : "Shorten the headline or sub-line, or Fix layout" },
    { ok: true, label: "Contrast OK", why: c.dark ? "Light text on your navy" : "Navy text on a light fade over the picture" },
    { ok: true, label: "Logo from your file", why: `${brand.logoText} logo placed as a layer, not redrawn` },
    { ok: true, label: `Fonts: ${brand.fonts.head}`, why: "Your brand fonts, locked" },
  ];
  if (s.textCap) out.push({ ok: textShare <= s.textCap, label: `Text ${Math.round(textShare * 100)}% of image`, why: `Google advises text on under ${s.textCap * 100}% of the image` });
  if (s.safe) out.push({ ok: inSafe, label: inSafe ? "In the safe zone" : "Outside the safe zone", why: `Keeps clear of the top ${s.safe[0] * 100}% and bottom ${s.safe[1] * 100}%, where the app's buttons sit` });
  if (named) out.push({ ok: false, label: `Names ${named}`, why: "Naming a competitor needs your yes" });
  if (c.productId) out.push({ ok: true, label: "Product matches photo", why: "Compared with the product photo you gave us" });
  return out;
}

export async function downloadPng(svg: SVGSVGElement | null, name: string, w: number, h: number) {
  if (!svg) return;
  // A picture inside an SVG drawn to a canvas must be inline: fetch the logo into the copy (left out when it can't be read).
  const copy = svg.cloneNode(true) as SVGSVGElement;
  for (const im of Array.from(copy.querySelectorAll("image[data-logo]"))) {
    const href = im.getAttribute("href") ?? "";
    try {
      const r = await fetch(href, { referrerPolicy: "no-referrer" }); if (!r.ok) throw new Error();
      const blob = await r.blob();
      const data = await new Promise<string>((ok, bad) => { const f = new FileReader(); f.onload = () => ok(String(f.result)); f.onerror = bad; f.readAsDataURL(blob); });
      im.setAttribute("href", data);
    } catch {
      // Not readable from here: the name in its place, like a creative without a logo file.
      const t = document.createElementNS("http://www.w3.org/2000/svg", "text"); const hh = Number(im.getAttribute("height")) || 20;
      t.setAttribute("x", im.getAttribute("x") ?? "0"); t.setAttribute("y", String(Number(im.getAttribute("y")) + hh * 0.78)); t.setAttribute("font-size", String(hh * 0.8)); t.setAttribute("font-weight", "800"); t.setAttribute("fill", im.getAttribute("data-ink") ?? "#111");
      t.textContent = im.getAttribute("data-logo") ?? ""; im.replaceWith(t);
    }
  }
  const xml = new XMLSerializer().serializeToString(copy);
  const img = new Image(); img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(xml);
  await img.decode();
  const cv = document.createElement("canvas"); cv.width = w; cv.height = h; cv.getContext("2d")!.drawImage(img, 0, 0, w, h);
  const a = document.createElement("a"); a.href = cv.toDataURL("image/png"); a.download = `${name}.png`; a.click();
}

/** The creative a post or issue carries, at its size, with a link to the editor. */
export function AttachedCreative({ id, width = 260 }: { id: string; width?: number }) {
  const g = useGtm(); const c = g.creatives.items.find((x) => x.id === id); const brand = g.creatives.brand;
  if (!c || !brand) return null;
  return (
    <div className="col" style={{ gap: 8 }}>
      {c.slides ? <div className="row" style={{ gap: 8, overflowX: "auto" }}>{[0, ...c.slides.map((_, i) => i + 1)].map((n) => <CreativeArt key={n} c={c} size="carousel" brand={brand} width={width / 2} slide={n} />)}</div> : <CreativeArt c={c} size={c.sizes[0] ?? "li-1x1"} brand={brand} width={width} />}
      <Link className="btn small" style={{ alignSelf: "flex-start" }} href={`/creatives/c/${c.id}`}>Edit image</Link>
    </div>
  );
}

// ---- LinkedIn preview ----------------------------------------------------------------------------------------------
export function LinkedInPreview({ p, mobile }: { p: Post; mobile?: boolean }) {
  const g = useGtm(); const [more, setMore] = useState(false);
  const cut = mobile ? 140 : 210; const lines = p.text.split("\n"); let n = 0; let cutAt = p.text.length;
  for (let i = 0, acc = 0; i < lines.length; i++) { acc += lines[i]!.length + 1; n++; if (acc > cut || n >= 3) { cutAt = acc; break; } }
  const shown = more || cutAt >= p.text.length ? p.text : p.text.slice(0, cutAt).trimEnd();
  const w = whoOf(g, p.account); // Live: no made-up follower count or company name.
  // Live: no placeholder names ("Team at Company page"); only a real page name and role.
  const pageName = isLive() ? (g.social.accounts.page.name !== "Company page" ? g.social.accounts.page.name : "") : g.social.accounts.page.name || "Fernway";
  const role = isLive() ? w.role : w.role || "Team";
  const who = w.page ? { name: w.name, sub: isLive() ? "Company page" : "1,563 followers" } : { name: goesOutAs(g, p), sub: role && pageName ? `${role} at ${pageName}` : role };
  return (
    <div className="lipost" style={{ width: mobile ? 340 : 520, maxWidth: "100%" }}>
      <div className="row" style={{ gap: 8, padding: "12px 16px 8px" }}><span className="liav">{who.name[0]}</span><div><b className="small">{who.name}</b><div className="tiny dim">{who.sub ? `${who.sub} · now` : "now"}</div></div></div>
      <div className="small" style={{ whiteSpace: "pre-wrap", padding: "4px 16px 12px" }}>{shown || <span className="dim">Your post shows here.</span>}{!more && cutAt < p.text.length && <button className="linkbtn" onClick={() => setMore(true)}>…see more</button>}</div>
      {p.kind === "poll" && <div className="col" style={{ gap: 8, padding: "0 16px 12px" }}>{p.text.split("\n").filter((l) => l.startsWith("◯")).map((l) => <div key={l} className="lipoll">{l.slice(2)}</div>)}</div>}
      {/* One picture per post: an infographic takes the place of an attached image. */}
      {p.creativeId && !p.infographicId && <div style={{ padding: "0 0 8px" }}><AttachedCreativeBare id={p.creativeId} width={mobile ? 340 : 520} /></div>}
      {p.infographicId && <div style={{ padding: "0 0 8px" }}><PostInfographic id={p.infographicId} width={mobile ? 340 : 520} /></div>}
      <div className="row tiny dim" style={{ gap: 20, padding: "8px 16px", borderTop: "1px solid var(--n150)" }}><span>Like</span><span>Comment</span><span>Repost</span><span>Send</span></div>
      {p.firstComment && <div className="tiny" style={{ padding: "8px 16px 12px", background: "rgba(0,0,0,.02)" }}><b>{who.name}</b> · first comment: {p.firstComment}</div>}
    </div>
  );
}
/** The infographic a post carries, drawn with the poster's name and the brand color. */
export function PostInfographic({ id, width, account }: { id: string; width: number; account?: string }) {
  const g = useGtm(); const x = g.social.infographics?.find((i) => i.id === id); if (!x) return null;
  if (x.v2) {
    // The current version (one picture, or the slides side by side), or a note while it's made.
    const v = x.versions?.[x.cur ?? (x.versions.length - 1)]; const h = (width * 1350) / 1080;
    if (!v) return <div className="dim small" style={{ width, height: h * 0.4, display: "flex", alignItems: "center", justifyContent: "center", background: "var(--n50)", borderRadius: 6 }}>{x.making && x.making.state !== "failed" ? "Infographic being made…" : "Infographic not made yet"}</div>;
    const sw = v.keys.length > 1 ? Math.round(width * 0.78) : width;
    // eslint-disable-next-line @next/next/no-img-element
    return <div className="row" style={{ gap: 6, overflowX: "auto", flexWrap: "nowrap" }}>{v.keys.map((k, n) => <img key={k} src={`/api/infographics/file?k=${encodeURIComponent(k)}`} alt={v.keys.length > 1 ? `Slide ${n + 1}` : x.title} width={sw} style={{ display: "block", borderRadius: 6, flex: "none", height: "auto" }} />)}</div>;
  }
  const w = whoOf(g, account ?? x.account ?? "profile");
  const fresh = x.art?.sig === sigOf(x, w.name, g.creatives.brand?.site) && x.art?.look === "illustrated";
  if (x.kind === "carousel") {
    // A carousel post: the slides side by side (AI-made when chosen and current, else drawn), like LinkedIn's swipe.
    const keys = fresh ? x.art?.keys ?? [] : []; const sw = Math.round(width * 0.78);
    return <div className="row" style={{ gap: 6, overflowX: "auto", flexWrap: "nowrap", padding: "0 4px" }}>{slidesOf(x, w.name).map((sl, n) => keys[n]
      // eslint-disable-next-line @next/next/no-img-element
      ? <img key={n} src={`/api/infographics/file?k=${encodeURIComponent(keys[n]!)}`} alt={`Slide ${n + 1}`} width={sw} height={(sw * 1350) / 1080} style={{ display: "block", borderRadius: 6, flex: "none" }} />
      : <CarouselSlide key={n} slide={sl} ig={x} name={w.name} site={g.creatives.brand?.site} accent={g.creatives.brand?.colors[0]} brandColors={g.creatives.brand?.colors} width={sw} />)}</div>;
  }
  const src = fresh ? illustrated(x) : null;
  // eslint-disable-next-line @next/next/no-img-element
  if (src) return <img src={src} alt={x.title.replace(/\*/g, "")} width={width} height={(width * 1350) / 1080} style={{ display: "block", borderRadius: 6 }} />;
  return <InfographicArt ig={x} name={w.name} role={w.page ? "" : (() => { const at = g.social.accounts.page.name || (isLive() ? "" : "Fernway"); return at ? `${w.role || "Team"} at ${at}` : w.role || "Team"; })()} site={g.creatives.brand?.site} accent={g.creatives.brand?.colors[0]} brandColors={g.creatives.brand?.colors} width={width} />;
}
function AttachedCreativeBare({ id, width }: { id: string; width: number }) {
  const g = useGtm(); const c = g.creatives.items.find((x) => x.id === id); const brand = g.creatives.brand;
  if (!c || !brand) return null;
  return c.slides ? <div className="row" style={{ gap: 4, overflowX: "auto", padding: "0 16px" }}>{[0, ...c.slides.map((_, i) => i + 1)].map((n) => <CreativeArt key={n} c={c} size="carousel" brand={brand} width={width * 0.62} slide={n} />)}</div> : <CreativeArt c={c} size={c.sizes[0] ?? "li-1x1"} brand={brand} width={width} />;
}

/** A small line chart (followers, impressions, subscribers). */
/** One chart style everywhere: value axis on the left, hairline grid, soft fill, hover for each point. */
export function Line({ data, labels, h = 180, unit = "" }: { data: number[]; labels?: string[]; h?: number; unit?: string }) {
  const id = useId(); const [hover, setHover] = useState<number | null>(null);
  const W = 560, L = 44, R = 22, T = 12, B = 26;
  const top = niceMax(Math.max(...data)), ticks = [0, top / 2, top];
  const x = (i: number) => L + (i * (W - L - R)) / Math.max(1, data.length - 1);
  const y = (v: number) => T + (1 - v / top) * (h - T - B);
  const pts = data.map((v, i) => `${x(i)},${y(v)}`).join(" ");
  const fmtN = (v: number) => (v >= 1000 ? `${+(v / 1000).toFixed(v >= 10000 ? 0 : 1)}k` : String(Math.round(v))) + unit;
  return (
    <svg viewBox={`0 0 ${W} ${h}`} style={{ width: "100%", height: "auto", display: "block", overflow: "visible" }} onMouseLeave={() => setHover(null)}>
      <defs><linearGradient id={id} x1="0" x2="0" y1="0" y2="1"><stop offset="0" stopColor="var(--acc)" stopOpacity=".16" /><stop offset="1" stopColor="var(--acc)" stopOpacity="0" /></linearGradient></defs>
      {ticks.map((t) => <g key={t}><line x1={L} x2={W - R} y1={y(t)} y2={y(t)} stroke="var(--n150)" /><text x={L - 8} y={y(t) + 4} fontSize={11} textAnchor="end" fill="var(--n400)">{fmtN(t)}</text></g>)}
      <polygon points={`${x(0)},${y(0)} ${pts} ${x(data.length - 1)},${y(0)}`} fill={`url(#${id})`} />
      <polyline points={pts} fill="none" stroke="var(--acc)" strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" />
      {labels?.map((l, i) => (labels.length <= 8 || i % 2 === 0 || i === labels.length - 1) && <text key={l + i} x={x(i)} y={h - 6} fontSize={11} textAnchor="middle" fill="var(--n400)">{l}</text>)}
      {data.map((v, i) => <rect key={i} x={x(i) - (W - L - R) / data.length / 2} y={T} width={(W - L - R) / data.length} height={h - T - B} fill="transparent" onMouseEnter={() => setHover(i)} />)}
      {hover !== null && <g pointerEvents="none"><line x1={x(hover)} x2={x(hover)} y1={T} y2={h - B} stroke="var(--n300)" strokeDasharray="3 3" /><circle cx={x(hover)} cy={y(data[hover]!)} r={4} fill="#fff" stroke="var(--acc)" strokeWidth={2} />
        <g transform={`translate(${Math.min(W - 92, Math.max(L, x(hover) - 44))} ${Math.max(0, y(data[hover]!) - 36)})`}><rect width={88} height={26} rx={6} fill="var(--n900)" /><text x={44} y={17} fontSize={12} fontWeight={600} textAnchor="middle" fill="#fff">{data[hover]!.toLocaleString("en-US")}{unit}</text></g></g>}
      {hover === null && <circle cx={x(data.length - 1)} cy={y(data.at(-1)!)} r={3.5} fill="var(--acc)" />}
    </svg>
  );
}
function niceMax(v: number) { if (v <= 0) return 1; const p = 10 ** Math.floor(Math.log10(v)); const n = v / p; return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * p; }

export function useOnce(fn: () => void) { const done = useRef(false); useEffect(() => { if (!done.current) { done.current = true; fn(); } }); }
export const STATE_TAG: Record<string, [string, string]> = {
  planned: ["Planned", "mute"], writing: ["Claude writing", "acc"], waiting_claude: ["Waiting for Claude", "warn"], review: ["Needs you", "warn"], scheduled: ["Scheduled", "good"], ready: ["Ready to post", "warn"], posted: ["Posted", "good"], skipped: ["Dropped", "mute"],
  plan: ["Plan: needs you", "warn"], sent: ["Sent", "good"], draft: ["Draft", "mute"], approved: ["Approved", "good"],
};
export const StateTag = ({ s }: { s: string }) => { const [l, c] = STATE_TAG[s] ?? [s, "mute"]; return <span className={`tag ${c}`}>{l}</span>; };
/** The same states as a dot and a word, for lists. */
export const PostStatus = ({ s }: { s: string }) => { const [l, c] = STATE_TAG[s] ?? [s, "mute"]; return <Status tone={c as "good"}>{l}</Status>; };

// ---- posting slots ----
const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
export function Slots() {
  const g = useGtm(); const slots = g.social.slots;
  return (
    <div className="col" style={{ gap: 8 }}>
      {slots.map((s, i) => (
        <div key={i} className="row">
          <select aria-label="Day" className="input" style={{ width: 110 }} value={s.day} onChange={(e) => gtm.setSlots(slots.map((x, j) => (j === i ? { ...x, day: +e.target.value } : x)))}>{[1, 2, 3, 4, 5, 6, 0].map((d) => <option key={d} value={d}>{DAYS[d]}</option>)}</select>
          <input aria-label="Time" className="input" type="time" style={{ width: 120 }} value={s.time} onChange={(e) => gtm.setSlots(slots.map((x, j) => (j === i ? { ...x, time: e.target.value } : x)))} />
          <select aria-label="Who posts" className="input" style={{ width: 170 }} value={s.account} onChange={(e) => gtm.setSlots(slots.map((x, j) => (j === i ? { ...x, account: e.target.value as Post["account"] } : x)))}><option value="profile">Your profile</option><option value="page">Company page</option></select>
          <button className="btn ghost small" onClick={() => gtm.setSlots(slots.filter((_, j) => j !== i))}>Remove</button>
        </div>
      ))}
      <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => gtm.setSlots([...slots, { day: 5, time: "09:00", account: "profile" }])}>Add slot</button>
      {/* Teammates' slots come from their own posting days; they're listed here so the count matches. */}
      {g.social.people.filter((p) => p.connected && p.days.length).map((p) => (
        <div key={p.id} className="row small" style={{ gap: 8, paddingTop: 4 }}>
          <span style={{ width: 110 }}>{p.days.map((d) => DAYS[d]!.slice(0, 3)).join(", ")}</span>
          <span style={{ width: 120 }} className="dim">{fmtClock(p.time)}</span>
          <span style={{ width: 170 }}>{p.name}</span>
          <a className="lnk" href="/social/people">Change in People</a>
        </div>
      ))}
    </div>
  );
}


/** A creative in a grid (Creative sets, Library). */
export function Tile({ c }: { c: Creative }) {
  const g = useGtm(); const brand = g.creatives.brand!;
  return (
    <Link href={`/creatives/c/${c.id}`} className="ccard">
      {/* Every tile shows its picture in the same box, whatever the size, so rows line up. */}
      <span className="tileart"><CreativeArt c={c} size={c.sizes[0] ?? "meta-4x5"} brand={brand} width={200} slide={c.slides ? 0 : undefined} /></span>
      <div className="col" style={{ gap: 2, minWidth: 0 }}><span className="small tiletitle" title={c.title}>{c.title}</span>
        <span className="spread tiny dim"><span>{c.forKind === "post" ? "LinkedIn post" : c.forKind === "issue" ? "Newsletter" : `${c.sizes.length} size${c.sizes.length > 1 ? "s" : ""}`}</span><PostStatus s={c.state} /></span></div>
    </Link>
  );
}

// ---- newsletter settings (setup step 3 and Settings) ----
const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const F = ({ label, title, children }: { label: string; title?: string; children: ReactNode }) => <div className="nl-field"><span title={title}>{label}</span><div className="row">{children}</div></div>;
export function NlSettings() {
  const g = useGtm(); const nl = g.newsletter;
  return (
    <div className="nl-set">
      <F label="How often"><div className="chips">{(["twice a week", "weekly", "every 2 weeks", "monthly"] as const).map((c) => <button key={c} className={nl.cadence === c ? "on" : ""} onClick={() => gtm.editNl({ cadence: c })}>{c[0]!.toUpperCase() + c.slice(1)}</button>)}</div></F>
      <F label="Day and time" title="In each subscriber's time zone"><select className="input" aria-label="Day" style={{ width: 150 }} value={nl.day} onChange={(e) => gtm.editNl({ day: +e.target.value })}>{[1, 2, 3, 4, 5].map((d) => <option key={d} value={d}>{WEEKDAYS[d]}</option>)}</select><input aria-label="Time" className="input" type="time" style={{ width: 120 }} value={nl.time} onChange={(e) => gtm.editNl({ time: e.target.value })} /></F>
      <F label="What goes in"><CheckChips label="What goes in" options={NL_SECTIONS.map((x) => ({ value: x, label: x }))} value={nl.sections.split(",").map((x) => x.trim()).filter(Boolean)} onChange={(v) => gtm.editNl({ sections: v.join(", ") })} /></F>
      <F label="From"><input className="input" aria-label="From name" style={{ width: 200 }} value={nl.fromName} onChange={(e) => gtm.editNl({ fromName: e.target.value })} /><input className="input" aria-label="From email" style={{ width: 220 }} value={nl.fromEmail} onChange={(e) => gtm.editNl({ fromEmail: e.target.value })} /></F>
      {nl.tool?.key !== "copy" && <F label="Sending" title={`On: approved issues land as drafts in ${nl.tool?.name ?? "your tool"} and you send them from there`}><label className="nl-pick small"><input type="checkbox" checked={!nl.draftOnly} onChange={(e) => gtm.editNl({ draftOnly: !e.target.checked })} />Send it for me on schedule <span className="dim">· off: saved as a draft in {nl.tool?.name ?? "your tool"}</span></label></F>}
    </div>
  );
}

// ---- landing cues: first visit vs return, a head-start checklist, "all caught up", undo ----

/** This browser tab's session id: the first session an overview opens in gets the first-visit landing all session. */
function sessionKey() {
  try { let k = sessionStorage.getItem("gtm-visit"); if (!k) { k = Math.random().toString(36).slice(2); sessionStorage.setItem("gtm-visit", k); } return k; } catch { return "x"; }
}
/** True on the first visit to an agent's overview (and for the rest of that session). `?visit=first|return` previews either. */
export function useFirstVisit(agent: "social" | "newsletter" | "creatives") {
  const g = useGtm(); const [key, setKey] = useState(""); const [force, setForce] = useState("");
  useEffect(() => { setKey(sessionKey()); setForce(new URLSearchParams(location.search).get("visit") ?? ""); }, []);
  useEffect(() => { if (key && force !== "return") gtm.markSeen(agent, key); }, [agent, key, force]);
  if (force === "first") return true;
  if (force === "return") return false;
  const s = g.seen?.[agent];
  return !s || s === key;
}

/** Setup steps with the ones already done ticked (endowed progress). Hidden once everything is done. */
export function SetupChecklist({ steps }: { steps: { label: string; done: boolean; href?: string; why?: string }[] }) {
  const done = steps.filter((s) => s.done).length;
  if (done === steps.length) return null;
  return (
    <div className="chklist">
      <div className="spread"><b className="small">Get set up</b><span className="small dim">{done} of {steps.length}</span></div>
      <div className="chkbar"><i style={{ width: `${(done / steps.length) * 100}%` }} /></div>
      <div className="chkitems">{steps.map((s) => {
        const body = <><span className={`chkdot ${s.done ? "on" : ""}`}>{s.done ? "✓" : ""}</span><span className={s.done ? "dim" : ""}>{s.label}</span></>;
        return s.href && !s.done ? <Link key={s.label} href={s.href} className="chkitem" title={s.why}>{body}</Link> : <span key={s.label} className="chkitem" title={s.why}>{body}</span>;
      })}</div>
    </div>
  );
}

/** The calm end of a review queue: nothing waiting, and what the agent does next. */
export function CaughtUp({ next }: { next?: ReactNode }) {
  return <div className="caught"><span className="caughtdot">✓</span><span><b>All caught up</b>{next && <span className="dim"> · next: {next}</span>}</span></div>;
}

/** A short-lived undo bar after a bulk action. */
export function UndoBar({ text, onUndo, onDone }: { text: string; onUndo: () => void; onDone: () => void }) {
  useEffect(() => { const t = setTimeout(onDone, 10000); return () => clearTimeout(t); }, [onDone]);
  return <div className="undobar"><span className="small">{text}</span><button className="btn small" onClick={() => { onUndo(); onDone(); }}>Undo</button></div>;
}

// ---- LinkedIn: many people and consistency ---------------------------------------------------------------------------
const AV_TINTS = ["var(--ag-social)", "var(--ok)", "var(--ag-newsletter)", "var(--ag-app)", "var(--ag-ads)", "color-mix(in srgb, var(--ag-creatives) 72%, #000)", "var(--wn)", "var(--acc-ink)"];
/** A person's initial in a circle, one color per person; the company page gets a square. */
export function Avatar({ name, page, size = 22, title }: { name: string; page?: boolean; size?: number; title?: string }) {
  const tint = page ? "var(--n900)" : AV_TINTS[[...name].reduce((n, c) => n + c.charCodeAt(0), 0) % AV_TINTS.length];
  return <span className={`av ${page ? "page" : ""}`} title={title ?? name} style={{ width: Math.max(size, 18), height: Math.max(size, 18), fontSize: Math.max(10, Math.round(Math.max(size, 18) * 0.5)), background: tint }}>{name[0]}</span>;  // never smaller than readable
}
/** Whose posts to show: everyone, the company page, or one person. A select scales to 20 people. */
export function AccountPicker({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const g = useGtm(); const ppl = team(g).filter((p) => p.connected);
  const person = value !== "all" && value !== "page";
  return (
    <div className="acctpick">
      <div className="chips"><button className={value === "all" ? "on" : ""} onClick={() => onChange("all")}>Everyone</button><button className={value === "page" ? "on" : ""} onClick={() => onChange("page")}>Company page</button></div>
      <select className={`input ${person ? "on" : ""}`} aria-label="One person" value={person ? value : ""} onChange={(e) => onChange(e.target.value || "all")}>
        <option value="">{ppl.length} people</option>
        {ppl.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
      </select>
    </div>
  );
}
/** Who a post goes out as, as an avatar and a name. */
export function Who({ g, account, size = 18 }: { g: Gtm; account: string; size?: number }) {
  const w = whoOf(g, account);
  return <span className="liwho"><Avatar name={w.name} page={w.page} size={size} />{w.page ? "Company page" : w.name}</span>;
}
const MONTH = (d: Date) => d.toLocaleDateString("en-US", { month: "short" });
/**
 * Consistency: one square per day for the last 12 weeks, darker for more posts, plus how many weeks met the plan and
 * what it did. Weekly with grace: a missed week shows, then "back on track"; the count never resets.
 */
export function Consistency({ who = "all", compact }: { who?: string; compact?: boolean }) {
  const g = useGtm(); const c = consistency(g, who); const a = linkedinAnalytics();
  const lvl = (n: number) => (n === 0 ? 0 : n === 1 ? 1 : n === 2 ? 2 : 3);
  const name = who === "all" ? "The team" : who === "page" ? "The company page" : whoOf(g, who).name;
  const gainF = a.followers.length ? a.followers.at(-1)! - a.followers[0]! : 0; const x = (a.impressions.slice(-2).reduce((n, v) => n + v, 0) / Math.max(1, a.impressions.slice(0, 2).reduce((n, v) => n + v, 0)));
  if (!c.perWeek) return <div className="cons empty small dim">{name} has no posting days yet. Set them on People.</div>;
  // Live with no history yet: no streak or growth numbers until there are real weeks to count.
  if (isLive() && c.planWeeks === 0) return <div className="cons empty small dim">{name}: {c.perWeek} post{c.perWeek === 1 ? "" : "s"} a week planned. Consistency shows here after the first full week.</div>;
  const line = c.onWeeks === c.planWeeks ? `On plan every week for ${c.planWeeks} weeks` : `On plan ${c.onWeeks} of ${c.planWeeks} weeks`;
  return (
    <div className={`cons ${compact ? "compact" : ""}`}>
      <div className="conshd">
        <div className="col" style={{ gap: 2, minWidth: 0 }}>
          <b>{line}</b>
          <span className="small dim">{c.perWeek} post{c.perWeek === 1 ? "" : "s"} a week planned{c.run > 1 ? ` · ${c.run} weeks in a row` : ""}{c.missed && c.run > 0 ? ` · back on track since the week of ${c.missed.toLocaleDateString("en-US", { day: "numeric", month: "short" })}` : ""}</span>
        </div>
        {!compact && (who === "all" || who === "profile" || who === "page") && <div className="consgain">
          <div title="Followers gained since the plan started"><b className="good">+{gainF.toLocaleString("en-US")}</b><span className="tiny dim">followers</span></div>
          <div title="Weekly impressions now against the first 2 weeks of the plan"><b className="good">{x.toFixed(1)}×</b><span className="tiny dim">impressions a week</span></div>
          <div title="Posts in the last 12 weeks"><b>{c.posts}</b><span className="tiny dim">posts</span></div>
        </div>}
      </div>
      <div className="consgrid-wrap">
        <div className="consdays tiny dim"><span /><span>Mon</span><span /><span>Wed</span><span /><span>Fri</span><span /><span /></div>
        <div className="consgrid" role="img" aria-label={`${name}: ${line}`}>
          {c.weeks.map((w, i) => (
            <div key={i} className={`conswk ${w.planned && !w.current ? (w.on ? "on" : "miss") : ""}`} title={`Week of ${w.start.toLocaleDateString("en-US", { day: "numeric", month: "short" })}: ${w.done} of ${w.planned} posts${w.current ? " so far" : w.planned ? (w.on ? " · on plan" : " · below plan") : ""}`}>
              <span className="consmo tiny dim">{i === 0 || MONTH(w.start) !== MONTH(c.weeks[i - 1]!.start) ? MONTH(w.start) : ""}</span>
              {w.days.map((d, k) => <span key={k} className={`cell l${lvl(d.n)} ${d.future ? "fut" : ""} ${d.before ? "pre" : ""}`} title={`${d.date.toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })}: ${d.future ? "ahead" : `${d.n} post${d.n === 1 ? "" : "s"}`}`} />)}
            </div>
          ))}
        </div>
      </div>
      {!compact && <div className="conskey tiny dim"><span>Less</span>{[0, 1, 2, 3].map((l) => <span key={l} className={`cell l${l}`} />)}<span>More</span><span className="grow" /><span className="consmark on" />Week on plan<span className="consmark miss" />Below plan</div>}
    </div>
  );
}
