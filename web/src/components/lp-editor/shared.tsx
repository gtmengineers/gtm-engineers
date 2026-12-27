"use client";
// Shared by the canvas editor and Compare: the page model load, the browser-side render (lib/lp-render.ts, the same
// renderer hosted pages use), CSS scoped per render so two accents can sit side by side, and a box that scales a 1180px
// page to fit its column.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { renderLp, type Brand, type RenderVersion } from "@/lib/lp-render";
import { KIND_LABEL, type Kind, type LpAccount, type LpPage, type LpVersion, type PartRule } from "@/lib/lp";
import { BASE_COLOR, type PageVersion, type ResolveCtx } from "@/lib/lp-versions";
import { BASE, versionView, type EditModel } from "@/lib/lp-edit";
import { DEMO_BRAND } from "@/lib/demo-lazy";

export const DESK = 1180, PHONE = 390;

export class ApiError extends Error { constructor(public status: number, message: string, public code = "") { super(message); } }
export async function api<T>(path: string, body?: unknown, method = body === undefined ? "GET" : "POST", keepalive = false): Promise<T> {
  const r = await fetch(path, method === "GET" ? { cache: "no-store" } : { method, keepalive, headers: { "content-type": "application/json" }, body: body === undefined ? undefined : JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new ApiError(r.status, j?.error ?? "That didn't work. Try again.", j?.code ?? "");
  return j as T;
}

/** GET /api/abm/lp/pages/<id>: everything the editor needs, once on open. */
export type PageModel = { page: LpPage; brand: Brand; accounts: LpAccount[]; versions: LpVersion[]; url: string; links: Record<string, string>; stats?: unknown;
  /** The proof library and ebooks, when the model carries them (proof blocks and ebook editions fill from them). */
  proof?: ResolveCtx["proof"]; ebooks?: ResolveCtx["ebooks"] };
export const toModel = (p: LpPage): EditModel => ({ name: p.name, sections: p.sections, versions: p.versions ?? [] });
/** The sample page in a workspace with no brand yet shows Fernway's (demo). */
export const brandFor = (m: Pick<PageModel, "brand" | "page">): Brand => (m.page.sample && !m.brand?.name ? DEMO_BRAND : m.brand);

/** Plain names for the outline and the selection chip. */
const NAME: Partial<Record<Kind, string>> = { nav: "Top bar", hero: "Hero", logos: "Customer logos", case: "Case study", asset: "Ebook + form", cta: "Closing CTA" };
export const sectionName = (k: Kind) => NAME[k] ?? KIND_LABEL[k];

export const versionOf = (m: EditModel, vid: string): PageVersion | null => (vid === BASE ? null : m.versions.find((v) => v.id === vid) ?? null);
export const colorOf = (m: EditModel, vid: string) => versionOf(m, vid)?.color ?? BASE_COLOR;
export const nameOf = (m: EditModel, vid: string) => versionOf(m, vid)?.name ?? "Base";
export const letterOf = (m: EditModel, vid: string) => versionOf(m, vid)?.letter ?? "B";

/** `.lp` rules scoped under one class, so several renders (two accents) live on one screen. */
export const scopeCss = (css: string, scope: string) => css.replaceAll(".lp", `.${scope} .lp`);

export type View = { html: string; css: string; fontHref: string; changed: string[]; hidden: string[] };
/** The page as one version shows it, rendered in the browser (no server call per switch). */
export function renderView(m: EditModel, vid: string, brand: Brand, parts: Record<string, PartRule>, o: { showChanges?: boolean; editable?: boolean; scope: string; changed?: string[]; lib?: Pick<ResolveCtx, "proof" | "ebooks"> }): View {
  const v = versionOf(m, vid);
  const { sections, changed, hidden } = versionView(m, vid, o.lib);
  const rv: RenderVersion | null = v ? { id: v.id, name: v.name, color: v.color, accent: v.accent, edition: v.edition } : null;
  const r = renderLp(sections, brand, { tagMode: "chips", parts, version: rv, changed: o.changed ?? changed, showChanges: o.showChanges, editable: o.editable, showHidden: true, form: { action: "#", disabled: true } });
  return { html: r.html, css: scopeCss(r.css, o.scope), fontHref: r.fontHref, changed, hidden };
}
/** Each section's own HTML out of a rendered page (thumbnails). */
export function sectionHtml(html: string): Record<string, string> {
  if (typeof document === "undefined") return {};
  const t = document.createElement("template"); t.innerHTML = html;
  return Object.fromEntries([...t.content.querySelectorAll<HTMLElement>("[data-sid]")].map((el) => [el.dataset.sid!, el.outerHTML]));
}

export function Fonts({ href }: { href: string }) {
  // One stylesheet link per font set; React dedupes nothing here, so keep it tiny.
  return <link rel="stylesheet" href={href} />;
}

/** A page `width` px wide, scaled down to fit its parent (never up). Height follows the scaled content. */
export function Scaled({ width, children, className, style, max = 1, innerRef, onScale }: { width: number; children?: ReactNode; className?: string; style?: CSSProperties; max?: number; innerRef?: (el: HTMLDivElement | null) => void; onScale?: (s: number) => void }) {
  const outer = useRef<HTMLDivElement>(null); const inner = useRef<HTMLDivElement>(null);
  const [s, setS] = useState(0); const [h, setH] = useState(0);
  const cb = useRef(onScale); cb.current = onScale;
  useLayoutEffect(() => {
    const o = outer.current, i = inner.current; if (!o || !i) return;
    const fit = () => { const k = Math.min(max, (o.parentElement?.clientWidth ?? o.clientWidth) / width); setS(k); setH(i.offsetHeight * k); cb.current?.(k); };
    fit();
    const ro = new ResizeObserver(fit); ro.observe(i); if (o.parentElement) ro.observe(o.parentElement);
    return () => ro.disconnect();
  }, [width, max]);
  return (
    <div ref={outer} className={className} style={{ width: width * s || "100%", height: h || undefined, position: "relative", overflow: "hidden", ...style }}>
      <div ref={(el) => { inner.current = el; innerRef?.(el); }} style={{ width, transform: `scale(${s || 0.0001})`, transformOrigin: "0 0", position: "absolute", left: 0, top: 0 }}>{children}</div>
    </div>
  );
}
/** A small picture of one section (or a page): rendered HTML at desktop width, scaled to `w`. The page fills the whole
 *  picture, so a short section (a top bar, a logo strip) sits on the page's own background, dark on dark designs. */
export function Thumb({ html, w, h, scope, page = DESK, cls = "lp" }: { html: string; w: number; h: number; scope: string; page?: number; cls?: string }) {
  return (
    <div className={`lpe-th ${scope}`} style={{ width: w, height: h }} aria-hidden>
      <div style={{ width: page, transform: `scale(${w / page})` }}><div className="lpw"><div className={cls} style={{ minHeight: Math.ceil((h * page) / w) + 2 }} dangerouslySetInnerHTML={{ __html: html }} /></div></div>
    </div>
  );
}

export const VTile = ({ color, letter, size = 18 }: { color: string; letter: string; size?: number }) => (
  <span className="lpe-lt" style={{ background: color, width: size, height: size, fontSize: size * 0.55 }}>{letter}</span>
);

/** Plain-words time ago for the save line. */
export const ago = (t: number) => { const s = Math.round((Date.now() - t) / 1000); return s < 5 ? "just now" : s < 60 ? `${s}s ago` : `${Math.round(s / 60)} min ago`; };

/** Re-render on a slow local clock (the "Saved 2 min ago" line). Purely local: never touches the network. */
export function useTick(ms: number) {
  const [, set] = useState(0);
  useEffect(() => { const t = setInterval(() => set((x) => x + 1), ms); return () => clearInterval(t); }, [ms]); // local-only
}
