// Landing page renderer (lib/lp-render.ts): a field's words with tags handled for the mode, escaping into marks or chips,
// and the section wrapper every block uses.
import type { Section } from "../lp";
import { HL, stripHL, TAG, TAG_RE } from "../abm-lp-tags";
import { defaultLayout, layoutOf } from "../lp-layouts";
import { bgOf } from "../lp-looks";
import { cells, esc, lines } from "./helpers";
import type { Ctx } from "./types";

/** A field's words with tags handled for the mode. Returns marker-bearing text; `E` escapes and turns markers into tags. */
export function wordsOf(s: Section, k: string, c: Ctx): string {
  const raw = String(s.f[k] ?? ""); const o = c.o; const mode = o.tagMode ?? "fill";
  const id = `${s.id}.${k}`, rule = o.parts?.[id];
  const fill = (t: string, hl: boolean) => { const missing: string[] = []; const text = t.replace(TAG_RE, (_m, key: string, fb?: string) => {
    const v = o.tags?.[key]?.trim(); const f = (fb ?? "").trim();
    if (mode === "chips") return `${HL.tag}${v || f || TAG[key]?.label || key}${HL.end}`;
    if (v) return hl ? `${HL.tag}${v}${HL.end}` : v;
    if (f) return hl ? `${HL.fb}${f}${HL.end}` : f;
    missing.push(key); return ""; });
    return { text: missing.length ? text.replace(/\s{2,}/g, " ").replace(/\s+([,.!?:;])/g, "$1").trim() : text, missing }; };
  const hl = mode === "highlight";
  const f = fill(raw, hl);
  const t = f.missing.length && rule?.fallback ? fill(rule.fallback, hl).text : f.text;
  return hl && o.ai?.includes(id) && t ? `${HL.ai}${stripHL(t)}${HL.end}` : t;
}
/** Escape, then markers → <mark>/<span class="tok">. */
export function E(s: string, c: Ctx) {
  const e = esc(s); const mode = c.o.tagMode ?? "fill";
  if (mode === "fill") return stripHL(e);
  if (mode === "chips") return e.replaceAll(HL.tag, '<span class="tok">').replaceAll(HL.fb, '<span class="tok">').replaceAll(HL.ai, '<span class="tok">').replaceAll(HL.end, "</span>");
  return e.replaceAll(HL.tag, '<mark class="pz">').replaceAll(HL.fb, '<mark class="pz fb" title="Fallback: this account has no value">').replaceAll(HL.ai, '<mark class="pz ai" title="Written by your Claude when published">').replaceAll(HL.end, "</mark>");
}

// ---- sections ------------------------------------------------------------------------------------------------------------
export function wrap(s: Section, c: Ctx, cls: string, inner: string, extra = "", tag = s.kind === "nav" ? "header" : s.kind === "footer" ? "footer" : "section") {
  const chg = c.o.changed?.includes(s.id);
  const name = { nav: "Top bar", hero: "Hero", logos: "Customer logos", asset: "Ebook + form", case: "Case study", cta: "Closing button", form: "Form", quote: "Testimonials", video: "Video", footer: "Footer", pricing: "Pricing" }[s.kind as string] ?? s.kind;
  // Layouts (lib/lp-layouts.ts): a non-default layout adds class L-<key>; a section that names one carries data-layout.
  const L = s.layout ? layoutOf(s) : ""; const lc = L && L !== defaultLayout(s.kind) ? ` L-${L}` : "";
  if (L) extra += ` data-layout="${esc(L)}"`;
  const bg = bgOf(s.f.bg); if (bg) cls += ` bg-${bg}`;
  return `<${tag} class="${cls}${lc}${chg ? " chg" : ""}${s.hidden ? " isHidden" : ""}" data-sid="${esc(s.id)}" data-kind="${s.kind}" data-name="${esc(name)}"${chg ? ' data-changed="1"' : ""}${extra}>${inner}</${tag}>`;
}
export const T = (s: Section, k: string, c: Ctx, tag = "span", cls = "") => { const w = wordsOf(s, k, c); return w ? `<${tag}${cls ? ` class="${cls}"` : ""}${c.o.editable ? ` data-k="${esc(s.id)}.${k}"` : ""}>${E(w, c)}</${tag}>` : ""; };
export const W = (s: Section, k: string, c: Ctx) => wordsOf(s, k, c);
export const items = (s: Section, k: string, c: Ctx) => lines(W(s, k, c)).map(cells);
export const sid_ = (s: Section) => ` id="${esc(s.id)}"`;
