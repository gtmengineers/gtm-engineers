// Ebook editions. An asset is a block document (cover, intro, chapters, a case study chapter, stats). Editions are
// copies made from the master without changing it: each edition swaps some blocks (the intro, the case study chapter,
// the stats; any block really) and can pull its case study and stats from the proof library. A page version gets the
// edition made for it, else the one for its industry, else the base. Pure: the reader page (server), the editor
// preview and the PDF use the same blocks.
//
//   Ebook   = { id, title, subtitle?, meta?, blocks: Block[], editions: Edition[] }
//   Block   = { id, kind: cover | intro | chapter | case | stats | checklist, title?, text?, items?, proofId? }
//   Edition = { id, name ("Manufacturing edition"), industries[], versionIds[], color?,
//               blocks: { [block id]: partial Block } }
//   editionFor(ebook, version)            → the edition a page version gets (null = base)
//   editionBlocks(ebook, editionId, lib)  → the blocks with the edition's swaps and proof filled (only approved proof)
//   readerHtml(ebook, editionId, brand, lib, { pdfUrl }) → the reader page (print stylesheet included)
import { industryScore, targetOf, usable, type ProofItem, type ProofStat } from "./lp-proof";
import type { PageVersion } from "./lp-versions";

export type EbookBlockKind = "cover" | "intro" | "chapter" | "case" | "stats" | "checklist";
export const EBOOK_BLOCK_LABEL: Record<EbookBlockKind, string> = { cover: "Cover", intro: "Intro", chapter: "Chapter", case: "Case study chapter", stats: "Numbers", checklist: "Checklist" };
export type EbookBlock = { id: string; kind: EbookBlockKind; title?: string; text?: string; items?: string[]; proofId?: string; proofIds?: string[] };
export type Edition = { id: string; name: string; industries: string[]; versionIds: string[]; color?: string; blocks: Record<string, Partial<Omit<EbookBlock, "id" | "kind">>> };
export type Ebook = { id: string; title: string; subtitle?: string; meta?: string; blocks: EbookBlock[]; editions: Edition[]; createdAt: string; updatedAt: string;
  /** The row's version (the editor's conflict check); never stored in the doc. */
  rev?: number };
export const BASE_EDITION = "base";
/** An asset section's id fields (kept by the page's save; not text): the ebook it opens and a fixed edition (else picked per version). */
export const ASSET_PICKS = ["asset", "edition_id"];

/** The edition a page version gets: one made for it, else the best industry match, else null (the base edition). */
export function editionFor(ebook: Pick<Ebook, "editions">, version: Pick<PageVersion, "id" | "audience" | "name"> | null | undefined, explicit?: string): Edition | null {
  if (explicit === BASE_EDITION) return null;
  if (explicit) { const e = ebook.editions.find((x) => x.id === explicit); if (e) return e; }
  if (!version) return null;
  const own = ebook.editions.find((e) => e.versionIds.includes(version.id)); if (own) return own;
  const t = targetOf(version.audience, { industries: [version.name] });
  let best: Edition | null = null, bs = 0;
  for (const e of ebook.editions) { const s = industryScore(e.industries, t.industries); if (s > bs) { bs = s; best = e; } }
  return bs >= 2 ? best : null;
}
export const editionName = (e: Edition | null, ebook?: Pick<Ebook, "title">) => e?.name ?? (ebook ? "Base edition" : "");

const statsOf = (ps: ProofItem[]): ProofStat[] => ps.flatMap((p) => p.stats).filter((s) => s.value).slice(0, 4);
/** The edition's blocks, proof filled. A block's proof that isn't approved is left out (never shown). */
export function editionBlocks(ebook: Ebook, editionId: string | null | undefined, lib: Record<string, ProofItem> | ProofItem[] = []): (EbookBlock & { stats?: ProofStat[]; quote?: string; who?: string; customer?: string; source?: string })[] {
  const ed = editionId && editionId !== BASE_EDITION ? ebook.editions.find((e) => e.id === editionId) : undefined;
  const byId = new Map((Array.isArray(lib) ? lib : Object.values(lib)).map((p) => [p.id, p]));
  const ok = (id?: string) => { const p = id ? byId.get(id) : undefined; return p && usable(p) ? p : undefined; };
  return ebook.blocks.map((b0) => {
    const b = { ...b0, ...(ed?.blocks[b0.id] ?? {}) } as EbookBlock;
    if (b.kind === "case") {
      const p = ok(b.proofId);
      if (!p) return { ...b, proofId: undefined };
      return { ...b, title: b.title || p.title, text: b.text || p.story || "", stats: p.stats.slice(0, 4), quote: p.quote, who: [p.person, [p.role, p.customer].filter(Boolean).join(", ")].filter(Boolean).join(" · "), customer: p.customer, source: p.source };
    }
    if (b.kind === "stats" && (b.proofIds?.length || b.proofId)) {
      const ps = [...(b.proofIds ?? []), ...(b.proofId ? [b.proofId] : [])].map(ok).filter((p): p is ProofItem => !!p);
      return { ...b, stats: statsOf(ps) };
    }
    return b;
  });
}

// ---- the reader page --------------------------------------------------------------------------------------------------------
type Brand = { name: string; logoUrl?: string; logoDarkUrl?: string; colors: string[]; fonts: { head: string; body: string } };
const esc = (s: unknown) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
const hex = (c: unknown, d: string) => (/^#[0-9a-f]{6}$/i.test(String(c ?? "")) ? String(c).toLowerCase() : d);
const fontOk = (f: string | undefined) => (/^[A-Za-z0-9 ]{2,40}$/.test(String(f ?? "")) ? f! : "Inter");
const brandAccent = (b: Brand) => hex(b.colors.find((c) => /^#[0-9a-f]{6}$/i.test(c) && !/^#(f|e)/i.test(c)), "#3b45e0");
function shade(c: string, k: number) { const p = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)); return `#${p.map((x) => Math.round(x * k).toString(16).padStart(2, "0")).join("")}`; }
function tint(c: string, k: number) { const p = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)); return `#${p.map((x) => Math.round(x * k + 255 * (1 - k)).toString(16).padStart(2, "0")).join("")}`; }
const para = (t?: string) => String(t ?? "").split(/\n{2,}|\n/).map((x) => x.trim()).filter(Boolean).map((x) => `<p>${esc(x)}</p>`).join("");

/** The reader page for one edition: cover, then each block; "Download PDF" when there is one; prints cleanly. */
export function readerHtml(ebook: Ebook, editionId: string | null | undefined, brand: Brand, lib: Record<string, ProofItem> | ProofItem[] = [], o: { pdfUrl?: string; noindex?: boolean; /** the editor's preview: its own toolbar has the one Download PDF */ noPdf?: boolean } = {}): string {
  const ed = editionId && editionId !== BASE_EDITION ? ebook.editions.find((e) => e.id === editionId) ?? null : null;
  const ac = hex(ed?.color, brandAccent(brand)); const head = fontOk(brand.fonts?.head), body = fontOk(brand.fonts?.body);
  const blocks = editionBlocks(ebook, ed?.id, lib);
  const cover = blocks.find((b) => b.kind === "cover");
  const title = cover?.title || ebook.title, sub = cover?.text || ebook.subtitle || "";
  let ch = 0;
  const html = blocks.filter((b) => b.kind !== "cover").map((b) => {
    switch (b.kind) {
      case "intro": return `<section class="intro"><h2>${esc(b.title || "Introduction")}</h2>${para(b.text)}</section>`;
      case "chapter": ch++; return `<section class="chap"><span class="n">Chapter ${ch}</span><h2>${esc(b.title)}</h2>${para(b.text)}${b.items?.length ? `<ul>${b.items.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>` : ""}</section>`;
      case "checklist": return `<section class="chap"><h2>${esc(b.title || "Checklist")}</h2><ul class="ck">${(b.items ?? []).map((x) => `<li>${esc(x)}</li>`).join("")}</ul></section>`;
      case "case": return b.title ? `<section class="case"><span class="n">Customer story${b.customer ? ` · ${esc(b.customer)}` : ""}</span><h2>${esc(b.title)}</h2>${para(b.text)}${b.stats?.length ? `<div class="stats">${b.stats.map((s) => `<div><b>${esc(s.value)}</b><span>${esc(s.label)}</span></div>`).join("")}</div>` : ""}${b.quote ? `<blockquote>“${esc(b.quote)}”${b.who ? `<cite>${esc(b.who)}</cite>` : ""}</blockquote>` : ""}</section>` : "";
      case "stats": return b.stats?.length ? `<section class="nums">${b.title ? `<h2>${esc(b.title)}</h2>` : ""}<div class="stats">${b.stats.map((s) => `<div><b>${esc(s.value)}</b><span>${esc(s.label)}</span></div>`).join("")}</div></section>` : "";
    }
    return "";
  }).join("");
  const fams = [...new Set([head, body])].map((f) => `family=${encodeURIComponent(f)}:wght@400;600;800`).join("&");
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${esc(title)}${ed ? ` · ${esc(ed.name)}` : ""}</title>${o.noindex !== false ? `<meta name="robots" content="noindex">` : ""}
<link rel="preconnect" href="https://fonts.googleapis.com"><link rel="stylesheet" href="https://fonts.googleapis.com/css2?${fams}&display=swap">
<style>
*{box-sizing:border-box}body{margin:0;background:#f4f4f7;color:#16161f;font:16px/1.65 '${body}',Inter,system-ui,sans-serif;-webkit-font-smoothing:antialiased}
.bar{position:sticky;top:0;z-index:5;display:flex;gap:12px;align-items:center;padding:10px 20px;background:#fff;border-bottom:1px solid #e8e8ef;font-size:14px}
.bar b{font-weight:800;white-space:nowrap}.bar .ttl{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}.bar .sp{flex:1}.bar a{background:${ac};color:#fff;text-decoration:none;font-weight:700;border-radius:9px;padding:8px 14px;white-space:nowrap;flex:none}
.doc{max-width:760px;margin:24px auto 60px;background:#fff;border-radius:14px;box-shadow:0 1px 2px rgb(0 0 0/.05),0 10px 30px rgb(20 20 40/.06);overflow:hidden}
.cover{background:linear-gradient(160deg,${shade(ac, .55)},${ac});color:#fff;padding:64px 56px 56px;min-height:420px;display:flex;flex-direction:column;justify-content:space-between;position:relative;overflow:hidden}
.cover:after{content:"";position:absolute;right:-90px;bottom:-90px;width:300px;height:300px;border-radius:50%;background:rgb(255 255 255/.1)}
.cover .clogo{display:block;height:30px;width:auto;max-width:200px;object-fit:contain;object-position:left;margin-bottom:22px}.cover .ed{font-size:12px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;opacity:.9}.cover h1{font:800 44px/1.08 '${head}',Inter,sans-serif;letter-spacing:-.03em;margin:18px 0 12px;max-width:16ch}
.cover p{margin:0;font-size:18px;color:#fff;opacity:.92;max-width:34ch}.cover .meta{font-size:13px;opacity:.8}.cover .by{font-weight:800;font-size:15px}
section{padding:36px 56px;border-top:1px solid #f0f0f5}h2{font:800 26px/1.2 '${head}',Inter,sans-serif;letter-spacing:-.02em;margin:4px 0 12px}
.n{font-size:12px;font-weight:800;letter-spacing:.08em;text-transform:uppercase;color:${ac}}p{margin:0 0 12px;color:#33334a}ul{padding-left:20px;color:#33334a}li{margin:4px 0}
.ck{list-style:none;padding:0}.ck li:before{content:"✓";display:inline-grid;place-items:center;width:20px;height:20px;border-radius:10px;background:${tint(ac, .14)};color:${ac};font-weight:800;font-size:12px;margin-right:10px}
.case{background:${tint(ac, .06)}}.stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px;margin:16px 0}
.stats div{background:#fff;border:1px solid #ececf3;border-radius:12px;padding:14px}.stats div:last-child{background:${ac};color:#fff;border-color:${ac}}.stats b{display:block;font:800 26px/1.1 '${head}',Inter,sans-serif;letter-spacing:-.02em}.stats span{font-size:13px;opacity:.85}
blockquote{margin:16px 0 0;background:#fff;border-left:4px solid ${ac};border-radius:10px;padding:16px 18px;font-size:17px}cite{display:block;margin-top:8px;font-style:normal;font-size:13px;color:#6a6a7a}
.foot{padding:22px 56px;color:#9a9aaa;font-size:12px;border-top:1px solid #f0f0f5}
@media (max-width:640px){.cover{padding:40px 24px;min-height:340px}.cover h1{font-size:32px}section{padding:26px 22px}.foot{padding:18px 22px}.doc{margin:0;border-radius:0}}
@media print{body{background:#fff}.bar{display:none}.doc{margin:0;box-shadow:none;border-radius:0;max-width:none}.cover{min-height:96vh;-webkit-print-color-adjust:exact;print-color-adjust:exact}section{break-inside:avoid}.case,.stats div{-webkit-print-color-adjust:exact;print-color-adjust:exact}}
</style></head><body><div class="bar">${brand.name ? `<b>${esc(brand.name)}</b>` : ""}<span class="ttl">${esc(title)}${ed ? ` · ${esc(ed.name)}` : ""}</span><span class="sp"></span>${o.noPdf ? "" : o.pdfUrl ? `<a href="${esc(o.pdfUrl)}">Download PDF</a>` : `<a href="javascript:print()">Save as PDF</a>`}</div>
<article class="doc"><header class="cover"><div>${/^https:\/\/[^\s"'<>]+$/.test(brand.logoDarkUrl ?? "") ? `<img class="clogo" src="${esc(brand.logoDarkUrl)}" alt="${esc(brand.name)}" referrerpolicy="no-referrer">` : ""}<span class="ed">${esc(ed?.name ?? (brand.name ? `${brand.name} playbook` : "Playbook"))}</span></div><div><h1>${esc(title)}</h1>${sub ? `<p>${esc(sub)}</p>` : ""}</div><div>${brand.name ? `<div class="by">${esc(brand.name)}</div>` : ""}${ebook.meta ? `<div class="meta">${esc(ebook.meta)}</div>` : ""}</div></header>
${html}<div class="foot">© ${new Date().getFullYear()}${brand.name ? ` ${esc(brand.name)}` : ""}</div></article></body></html>`;
}

/** A new edition: a copy of Base (no own words) or of another edition (its changed blocks), with a name and the
 *  industries it's for. "Healthcare" → "Healthcare edition". The editor's "+ Add edition". */
export function newEdition(e: Pick<Ebook, "editions">, o: { id: string; name: string; industries: string[]; from?: string; color: string }): Edition {
  const src = o.from && o.from !== BASE_EDITION ? e.editions.find((x) => x.id === o.from) : undefined;
  const name = o.name.trim();
  return { id: o.id, name: /edition$/i.test(name) ? name : `${name} edition`, industries: o.industries.map((x) => x.trim()).filter(Boolean), versionIds: [], color: o.color,
    blocks: src ? JSON.parse(JSON.stringify(src.blocks)) : {} };
}

// ---- untrusted input → an ebook --------------------------------------------------------------------------------------------
const KINDS: EbookBlockKind[] = ["cover", "intro", "chapter", "case", "stats", "checklist"];
const clean = (s: unknown, n: number) => String(s ?? "").replace(/<[^>]*>/g, "").replace(/[ \t]+/g, " ").trim().slice(0, n);
const idOk = (s: unknown) => (/^[\w-]{2,40}$/.test(String(s ?? "")) ? String(s) : "");
const items = (v: unknown) => (Array.isArray(v) ? v : String(v ?? "").split("\n")).map((x) => clean(x, 300)).filter(Boolean).slice(0, 20);
function cleanBlockPart(b: any): Partial<Omit<EbookBlock, "id" | "kind">> {
  const o: Partial<Omit<EbookBlock, "id" | "kind">> = {};
  if (b && "title" in b) o.title = clean(b.title, 160);
  if (b && "text" in b) o.text = String(b.text ?? "").replace(/<[^>]*>/g, "").slice(0, 6000);
  if (b && "items" in b) o.items = items(b.items);
  if (b && "proofId" in b) o.proofId = idOk(b.proofId) || undefined;
  if (b && "proofIds" in b) o.proofIds = (Array.isArray(b.proofIds) ? b.proofIds : []).map(idOk).filter(Boolean).slice(0, 8);
  return o;
}
export function cleanEbook(b: any, cur?: Ebook): Omit<Ebook, "id" | "createdAt" | "updatedAt"> {
  const blocks: EbookBlock[] = b && Array.isArray(b.blocks)
    ? b.blocks.slice(0, 40).map((x: any, i: number) => ({ id: idOk(x?.id) || `b${i + 1}_${Math.random().toString(36).slice(2, 6)}`, kind: KINDS.includes(x?.kind) ? x.kind : "chapter", ...cleanBlockPart(x) }))
    : cur?.blocks ?? [{ id: "b_cover", kind: "cover", title: clean(b?.title, 160) || "Untitled", text: "" }];
  const ids = new Set(blocks.map((x) => x.id));
  const editions: Edition[] = b && Array.isArray(b.editions)
    ? b.editions.slice(0, 20).map((e: any, i: number) => ({
      id: idOk(e?.id) && e.id !== BASE_EDITION ? e.id : `ed_${i + 1}_${Math.random().toString(36).slice(2, 6)}`, name: clean(e?.name, 60) || "New edition",
      industries: items(e?.industries).map((x) => x.slice(0, 60)).slice(0, 12), versionIds: (Array.isArray(e?.versionIds) ? e.versionIds : []).map(idOk).filter(Boolean).slice(0, 20),
      ...(/^#[0-9a-f]{6}$/i.test(String(e?.color)) ? { color: String(e.color).toLowerCase() } : {}),
      blocks: Object.fromEntries(Object.entries(e?.blocks && typeof e.blocks === "object" ? e.blocks : {}).filter(([k]) => ids.has(k)).map(([k, v]) => [k, cleanBlockPart(v)])),
    }))
    : cur?.editions ?? [];
  return { title: b && "title" in b ? clean(b.title, 160) || cur?.title || "Untitled" : cur?.title ?? "Untitled", subtitle: b && "subtitle" in b ? clean(b.subtitle, 240) || undefined : cur?.subtitle,
    meta: b && "meta" in b ? clean(b.meta, 80) || undefined : cur?.meta, blocks, editions };
}

// ---- the ebook editor: only what changed, per block ---------------------------------------------------------------
//   EbookPatch = { rev?, title?, subtitle?, meta?, blocks? (whole list: add / remove / reorder),
//     base?: { [block id]: block fields }   base words of those blocks (fields given replace)
//     eds?:  { [edition id]: null (remove) | { name?, industries?, color?, versionIds?,
//              blocks?: { [block id]: fields (the whole override for that block) | null (Reset to Base) } } } }
//   A new edition id in `eds` with a name adds it. The result goes through cleanEbook (same limits as a whole save).
export type BlockFields = Partial<Omit<EbookBlock, "id" | "kind">>;
export type EditionPatch = { name?: string; industries?: string[]; color?: string | null; versionIds?: string[]; blocks?: Record<string, BlockFields | null> };
export type EbookPatch = { rev?: number; title?: string; subtitle?: string; meta?: string; blocks?: EbookBlock[]; base?: Record<string, BlockFields>; eds?: Record<string, EditionPatch | null> };
export const BLOCK_FIELDS = ["title", "text", "items", "proofId", "proofIds"] as const;
/** What each block kind lets a person edit (the case chapter and numbers pick from the proof library). */
export const FIELDS_OF: Record<EbookBlockKind, readonly (typeof BLOCK_FIELDS)[number][]> = {
  cover: ["title", "text"], intro: ["title", "text"], chapter: ["title", "text", "items"], case: ["proofId", "title", "text"], stats: ["title", "proofIds"], checklist: ["title", "items"],
};
const has = (v: unknown) => v !== undefined && v !== null && !(Array.isArray(v) && !v.length) && v !== "";
/** The fields an edition changes on a block (empty = it follows Base). */
export function changedFields(ebook: Pick<Ebook, "editions">, editionId: string, blockId: string): string[] {
  const o = ebook.editions.find((e) => e.id === editionId)?.blocks[blockId];
  return o ? Object.entries(o).filter(([, v]) => has(v)).map(([k]) => k) : [];
}
/** The block as an edition shows it (its override over the base; proof not filled). */
export function blockFor(ebook: Pick<Ebook, "blocks" | "editions">, editionId: string, blockId: string): EbookBlock | undefined {
  const b = ebook.blocks.find((x) => x.id === blockId); if (!b) return undefined;
  const o = editionId === BASE_EDITION ? undefined : ebook.editions.find((e) => e.id === editionId)?.blocks[blockId];
  return { ...b, ...Object.fromEntries(Object.entries(o ?? {}).filter(([, v]) => has(v))) } as EbookBlock;
}
/** Apply a patch to the current ebook (pure). Unknown block ids are ignored; the caller cleans the result. */
export function applyEbookPatch(cur: Ebook, p: EbookPatch): Ebook {
  const pick = (f: BlockFields | null | undefined) => Object.fromEntries(BLOCK_FIELDS.filter((k) => f && k in f).map((k) => [k, (f as any)[k]])) as BlockFields;
  let blocks = Array.isArray(p.blocks) ? p.blocks : cur.blocks.map((b) => ({ ...b }));
  if (p.base) blocks = blocks.map((b) => (p.base![b.id] ? { ...b, ...pick(p.base![b.id]) } : b));
  let editions = cur.editions.map((e) => ({ ...e, blocks: { ...e.blocks } }));
  for (const [id, ep] of Object.entries(p.eds ?? {})) {
    if (id === BASE_EDITION) continue;
    if (ep === null) { editions = editions.filter((e) => e.id !== id); continue; }
    let e = editions.find((x) => x.id === id);
    if (!e) { if (!ep.name) continue; e = { id, name: ep.name, industries: [], versionIds: [], blocks: {} }; editions.push(e); }
    if (ep.name !== undefined) e.name = ep.name;
    if (ep.industries !== undefined) e.industries = ep.industries;
    if (ep.versionIds !== undefined) e.versionIds = ep.versionIds;
    if (ep.color !== undefined) { if (ep.color) e.color = ep.color; else delete e.color; }
    for (const [bid, f] of Object.entries(ep.blocks ?? {})) {
      const o = f === null ? {} : Object.fromEntries(Object.entries(pick(f)).filter(([, v]) => has(v)));
      if (Object.keys(o).length) e.blocks[bid] = o; else delete e.blocks[bid];
    }
  }
  return { ...cur, title: p.title ?? cur.title, subtitle: p.subtitle ?? cur.subtitle, meta: p.meta ?? cur.meta, blocks, editions };
}
