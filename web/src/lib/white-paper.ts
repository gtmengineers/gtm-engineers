// A white paper from an uploaded plan becomes a download: its written draft becomes an
// ebook (cover, intro, a chapter per H2; the branded PDF comes from the ebook, pipeline/abm-lp/pdf.ts) and a sign-up
// page (the landing page builder's "Report download": cover, what's inside, a short form that sends the PDF). Pure.
import type { EbookBlock } from "./lp-ebook";

const plain = (s: string) => s
  .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
  .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
  .replace(/\*\*([^*]+)\*\*|__([^_]+)__/g, "$1$2")
  .replace(/(^|\s)[*_]([^*_\n]+)[*_]/g, "$1$2")
  .replace(/`([^`]+)`/g, "$1")
  .replace(/^\s*[-*+]\s+/gm, "• ")
  .replace(/^#{3,6}\s+/gm, "")
  .replace(/<[^>]*>/g, "")
  .replace(/\n{3,}/g, "\n\n").trim();

/** The draft (markdown) split into the ebook's blocks: the H1 (else the given title) on the cover, what comes before
 *  the first H2 as the intro, then a chapter per H2. */
export function ebookFromDraft(md: string, fallbackTitle: string): { title: string; subtitle: string; blocks: Omit<EbookBlock, "id">[] } {
  const text = String(md ?? "").replace(/\r/g, "");
  const h1 = /^#\s+(.+)$/m.exec(text)?.[1]?.trim();
  const title = (h1 || fallbackTitle || "White paper").replace(/[*_`]/g, "").slice(0, 160);
  const body = h1 ? text.replace(/^#\s+.+$/m, "") : text;
  const parts = body.split(/^##\s+/m);
  const intro = plain(parts[0] ?? "");
  const chapters = parts.slice(1).map((p) => { const nl = p.indexOf("\n"); return { title: plain(nl < 0 ? p : p.slice(0, nl)).slice(0, 160), text: plain(nl < 0 ? "" : p.slice(nl + 1)).slice(0, 6000) }; }).filter((c) => c.title);
  const subtitle = (intro.split(/(?<=[.!?])\s/)[0] ?? "").slice(0, 200);
  const blocks: Omit<EbookBlock, "id">[] = [{ kind: "cover", title, text: subtitle }];
  if (intro) blocks.push({ kind: "intro", title: "Introduction", text: intro.slice(0, 6000) });
  if (chapters.length) blocks.push(...chapters.slice(0, 30).map((c) => ({ kind: "chapter" as const, title: c.title, text: c.text })));
  else if (!intro) blocks.push({ kind: "chapter", title, text: plain(body).slice(0, 6000) });
  return { title, subtitle, blocks };
}

/** The sign-up page's sections: the cover with the title, what's inside (the chapter titles), the download form that
 *  sends this ebook. Only the white paper's own words; nothing made up. */
export function downloadSections(o: { title: string; subtitle: string; chapters: string[]; ebookId: string; meta: string }) {
  const inside = o.chapters.slice(0, 5);
  return [
    { id: "wp_hero", kind: "hero", layout: "ebook", f: { eyebrow: "White paper", headline: o.title, sub: o.subtitle, button: "Get the white paper", link: "#wp_get", note: "", meta: o.meta } },
    ...(inside.length >= 2 ? [{ id: "wp_inside", kind: "takeaways", f: { title: "What’s inside", items: inside.join("\n") } }] : []),
    { id: "wp_get", kind: "asset", f: { edition: "White paper", title: o.title, items: inside.slice(0, 4).join("\n"), meta: o.meta, form_title: "Get your copy", fields: "Work email\nCompany", button: "Send me the white paper", asset: o.ebookId } },
  ];
}
