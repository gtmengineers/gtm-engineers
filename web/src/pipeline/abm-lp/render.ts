// A hosted page as HTML in the editor's call shape (the page with one company's values), drawn by lib/lp-render.ts.
// Text is escaped everywhere; links are http(s), #anchors or /paths; personalized versions are kept out of search engines.
import { fillTags } from "../../lib/abm-lp-tags";
import { renderDocument, type Brand } from "../../lib/lp-render";
import type { LpPage } from "../../lib/lp";

export type { Brand } from "../../lib/lp-render";
export type RenderOpts = { values: Record<string, string> | null; tagSrc?: string; formAction: string; hidden?: Record<string, string>; sent?: boolean; preview?: string;
  /** Tag values for this visitor's account; null = everyone else, so each tag shows its fallback. */
  tags?: Record<string, string> | null;
  /** The editor's preview: personalized words highlighted; `ai` = AI parts not written yet (marked as such). */
  highlight?: boolean; ai?: string[] };

export function renderPage(page: Pick<LpPage, "sections" | "parts" | "seo">, brand: Brand, o: RenderOpts): string {
  const vals = o.values ?? {};
  const sections = page.sections.map((s) => {
    const mine = Object.entries(vals).filter(([id, v]) => v !== "" && id.startsWith(`${s.id}.`));
    return mine.length ? { ...s, f: { ...s.f, ...Object.fromEntries(mine.map(([id, v]) => [id.slice(s.id.length + 1), v])) } } : s;
  });
  const personal = Object.keys(vals).length > 0;
  const hero = sections.find((x) => x.kind === "hero");
  const seoT = fillTags(page.seo.title, o.tags).text;
  const title = (personal || o.tags) && hero ? fillTags([hero.f.headline, hero.f.accent].filter(Boolean).join(" "), o.tags).text || seoT : seoT;
  return renderDocument(sections, brand, {
    title, description: fillTags(page.seo.description, o.tags).text, noindex: personal || !!o.preview, tagSrc: o.tagSrc, previewBar: o.preview,
    tags: o.tags, tagMode: o.highlight ? "highlight" : "fill", ai: o.ai, parts: page.parts, form: { action: o.formAction, hidden: o.hidden, sent: o.sent },
  });
}
