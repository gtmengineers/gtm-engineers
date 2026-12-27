"use client";
// Page pictures rendered in the browser with the shared renderer, from the page model loaded once (nothing per card
// from the server).
//   <LpCanvas input={renderInput(...)} />  renders the page into a shadow root (the app's CSS can't reach it, and the
//   page's CSS can't leak out), at `width` (1180 desktop, 390 phone) scaled to the box. One constructed stylesheet per
//   distinct page CSS, shared by every card that uses it; the font link added to <head> once.
//   lazy: renders when the card scrolls near the screen (IntersectionObserver), through a queue that does at most
//   MAX_PER_FRAME renders a frame, so a grid of 200 companies never freezes the tab.
//   fit "clip": the box's own height (thumbnails); "full": the box grows to the page's height (preview, inside a
//   scrolling frame).
import { useEffect, useRef } from "react";
import { renderLp, type Brand, type RenderOpts } from "@/lib/lp-render";
import type { Section } from "@/lib/lp";

export type PaintInput = { sections: Section[]; brand: Brand; opts: RenderOpts };
const MAX_PER_FRAME = 2;
const HOST_CSS = `:host{display:block;position:relative;overflow:hidden;contain:content}.scaler{position:absolute;left:0;top:0;transform-origin:0 0}a,button,input{cursor:default}`;

// ---- shared stylesheets and fonts --------------------------------------------------------------------------------------
const sheets = new Map<string, CSSStyleSheet>();
const canAdopt = () => typeof CSSStyleSheet !== "undefined" && "replaceSync" in CSSStyleSheet.prototype && "adoptedStyleSheets" in Document.prototype;
function sheet(css: string): CSSStyleSheet | null {
  if (!canAdopt()) return null;
  let s = sheets.get(css);
  if (!s) { s = new CSSStyleSheet(); s.replaceSync(css); sheets.set(css, s); if (sheets.size > 40) sheets.delete(sheets.keys().next().value!); }
  return s;
}
const fonts = new Set<string>();
function font(href: string) {
  if (fonts.has(href) || typeof document === "undefined") return;
  fonts.add(href);
  const l = document.createElement("link"); l.rel = "stylesheet"; l.href = href; document.head.appendChild(l);
}

// ---- the render queue -----------------------------------------------------------------------------------------------------
const queue: { el: Element; job: () => void }[] = [];
let pumping = false;
function pump() {
  if (pumping) return;
  pumping = true;
  requestAnimationFrame(() => {
    const t0 = performance.now();
    for (let n = 0; queue.length && n < MAX_PER_FRAME && performance.now() - t0 < 12; n++) queue.shift()!.job();
    pumping = false;
    if (queue.length) pump();
  });
}
function enqueue(el: Element, job: () => void) {
  const i = queue.findIndex((x) => x.el === el);
  if (i >= 0) queue.splice(i, 1);
  queue.push({ el, job }); pump();
}
function dequeue(el: Element) { const i = queue.findIndex((x) => x.el === el); if (i >= 0) queue.splice(i, 1); }

/** Renders `input` into `host`'s shadow root at `width` px, scaled to the host's width. Returns a function that rescales. */
function paint(host: HTMLElement, input: PaintInput, width: number, fit: "clip" | "full") {
  const root = host.shadowRoot ?? host.attachShadow({ mode: "open" });
  const { html, css, fontHref } = renderLp(input.sections, input.brand, input.opts);
  font(fontHref);
  const a = sheet(HOST_CSS), b = sheet(css);
  if (a && b) { root.adoptedStyleSheets = [a, b]; root.innerHTML = `<div class="scaler" style="width:${width}px">${html}</div>`; }
  else root.innerHTML = `<style>${HOST_CSS}${css}</style><div class="scaler" style="width:${width}px">${html}</div>`;
  if (!host.dataset.bound) {
    host.dataset.bound = "1";
    // A rendered page is a picture here: links don't navigate the app.
    root.addEventListener("click", (e) => { if ((e.target as Element)?.closest?.("a,button,form")) e.preventDefault(); });
    root.addEventListener("submit", (e) => e.preventDefault());
  }
  return () => {
    const s = root.querySelector<HTMLElement>(".scaler"); if (!s) return;
    const k = host.clientWidth / width;
    s.style.transform = `scale(${k})`;
    if (fit === "full") host.style.height = `${Math.ceil(s.offsetHeight * k)}px`;
  };
}

export function LpCanvas({ input, width = 1180, lazy = false, fit = "clip", className, style, label }: { input: PaintInput | null; width?: number; lazy?: boolean; fit?: "clip" | "full"; className?: string; style?: React.CSSProperties; label?: string }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const host = ref.current; if (!host || !input) return;
    let rescale: (() => void) | null = null, done = false;
    const run = () => { if (done) return; done = true; rescale = paint(host, input, width, fit); rescale(); };
    const ro = new ResizeObserver(() => rescale?.());
    ro.observe(host);
    let io: IntersectionObserver | null = null;
    if (lazy && "IntersectionObserver" in window) {
      io = new IntersectionObserver((es) => { if (es.some((e) => e.isIntersecting)) { io?.disconnect(); enqueue(host, run); } }, { rootMargin: "400px 0px" });
      io.observe(host);
    } else run();
    // "full" pages grow when fonts and logos arrive.
    const scaler = () => host.shadowRoot?.querySelector(".scaler");
    let ro2: ResizeObserver | null = null;
    if (fit === "full") { const t = setTimeout(() => { const s = scaler(); if (s) { ro2 = new ResizeObserver(() => rescale?.()); ro2.observe(s); } }, 0); return () => { clearTimeout(t); ro.disconnect(); ro2?.disconnect(); io?.disconnect(); dequeue(host); }; }
    return () => { ro.disconnect(); io?.disconnect(); dequeue(host); };
  }, [input, width, lazy, fit]);
  return <div ref={ref} className={className} style={style} role="img" aria-label={label ?? "Page preview"} />;
}
