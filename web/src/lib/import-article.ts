// New content › "I already have it": the customer's own article, pasted (rich or plain), uploaded (.docx,
// .md, .txt, .html) or read from a link, turned into the editor's blocks. No AI, nothing written: their text as is.
// Pure, runs in the browser and in tests (no DOM): HTML and Word are turned into simple Markdown first, then one parser.
import { uid } from "./uid";
import type { Block } from "./types";

const ENT: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " ", rsquo: "’", lsquo: "‘", rdquo: "”", ldquo: "“", ndash: "–", mdash: "—", hellip: "…", copy: "©", reg: "®", trade: "™", bull: "•", middot: "·" };
export const decode = (t: string) => t.replace(/&(#x[0-9a-f]+|#\d+|[a-z]+);/gi, (m, e: string) => {
  if (e[0] === "#") { const n = e[1] === "x" || e[1] === "X" ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10); return Number.isFinite(n) && n > 0 && n < 0x110000 ? String.fromCodePoint(n) : m; }
  return ENT[e.toLowerCase()] ?? m;
});

/** Inline Markdown to plain text (the editor's blocks are plain text): **bold**, _em_, `code`, [anchor](url), <tags>. */
const inline = (t: string) => t
  .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
  .replace(/\[([^\]]+)\]\((?:[^()]|\([^)]*\))*\)/g, "$1")
  .replace(/(\*\*|__)(.+?)\1/g, "$2").replace(/(^|[^\w*])\*(?!\s)([^*\n]+?)\*(?!\w)/g, "$1$2").replace(/(^|\W)_(?!\s)([^_\n]+?)_(?!\w)/g, "$1$2")
  .replace(/`([^`]+)`/g, "$1").replace(/<[^>]+>/g, "").replace(/\\([\\`*_{}[\]()#+\-.!|])/g, "$1")
  .replace(/[ \t]+/g, " ").trim();

const LIST = /^\s*(?:[-*+•]|\d+[.)])\s+/;
const isTableRow = (l: string) => /^\s*\|.*\|\s*$/.test(l);

/** Markdown (or plain text: blank lines split paragraphs) to blocks. # → H1, ## and deeper → H2, lists, tables, images. */
export function markdownToBlocks(md: string): Block[] {
  const out: Block[] = [];
  const add = (kind: Block["kind"], text: string) => { const t = kind === "list" || kind === "table" ? text.trim() : inline(text); if (t) out.push({ id: uid(), kind, text: t }); };
  const lines = md.replace(/\r\n?/g, "\n").replace(/^---\n[\s\S]*?\n---\n/, "").split("\n");
  let para: string[] = []; let list: string[] = []; let table: string[] = [];
  const flush = () => {
    if (para.length) { add("p", para.join(" ")); para = []; }
    if (list.length) { const num = list.every((l) => /^\s*\d+[.)]\s/.test(l)); add("list", list.map((l, i) => `${num ? `${i + 1}.` : "•"} ${inline(l.replace(LIST, ""))}`).join("\n")); list = []; }
    if (table.length) { add("table", table.map((r) => r.trim()).filter((r) => !/^\|[\s:|-]+\|$/.test(r)).join("\n")); table = []; }
  };
  for (let i = 0; i < lines.length; i++) {
    const raw = lines[i]!; const l = raw.trim();
    // A blank line inside a list (a "loose" list) keeps it going, unless the next list is the other kind.
    if (!l) { const nx = lines[i + 1] ?? ""; if (list.length && LIST.test(nx) && /^\s*\d/.test(nx) === /^\s*\d/.test(list[list.length - 1]!)) continue; flush(); continue; }
    if (/^```/.test(l)) { flush(); const code: string[] = []; while (++i < lines.length && !/^```/.test(lines[i]!.trim())) code.push(lines[i]!); add("p", code.join(" ")); continue; }
    const h = l.match(/^(#{1,6})\s+(.*?)\s*#*$/);
    if (h) { flush(); add(h[1]!.length === 1 ? "h1" : "h2", h[2]!); continue; }
    // Setext headings: "Title\n=====" and "Section\n-----".
    if (para.length === 1 && /^=+$/.test(l)) { const t = para[0]!; para = []; add("h1", t); continue; }
    if (para.length === 1 && /^-{3,}$/.test(l)) { const t = para[0]!; para = []; add("h2", t); continue; }
    if (/^([-*_])(\s*\1){2,}$/.test(l)) { flush(); continue; }
    const img = l.match(/^!\[([^\]]*)\]\(([^)]*)\)$/);
    if (img) { flush(); add("image", img[1]?.trim() || "Image from your article"); continue; }
    if (isTableRow(l)) { if (para.length || list.length) flush(); table.push(l); continue; }
    if (LIST.test(raw)) { if (para.length || table.length) flush(); list.push(l); continue; }
    if (list.length && /^\s{2,}\S/.test(raw)) { list[list.length - 1] += ` ${l}`; continue; }
    if (table.length || list.length) flush();
    para.push(l.replace(/^>\s?/, ""));
  }
  flush();
  return out;
}

/** HTML (a pasted page, a saved .html file or an article from a link) to Markdown, then blocks. Keeps the article's
 *  own part when it has one (<article>, else <main>), and drops scripts, menus, headers, footers and sidebars. */
export function htmlToMarkdown(html: string): string {
  let h = html.replace(/<!--[\s\S]*?-->/g, "").replace(/<(script|style|noscript|template|svg|head|nav|footer|aside|form|button|iframe)\b[\s\S]*?<\/\1>/gi, "");
  const part = h.match(/<article\b[^>]*>([\s\S]*)<\/article>/i)?.[1] ?? h.match(/<main\b[^>]*>([\s\S]*)<\/main>/i)?.[1];
  if (part && part.replace(/<[^>]+>/g, "").trim().length > 200) h = part;
  else h = h.replace(/<header\b[\s\S]*?<\/header>/gi, (m) => (/<h1\b/i.test(m) ? m : ""));
  // Word and Google Docs mark headings with styles too; their real <hN> tags come first.
  h = h.replace(/<h1\b[^>]*>([\s\S]*?)<\/h1>/gi, (_m, t) => `\n\n# ${flat(t)}\n\n`)
    .replace(/<h([2-6])\b[^>]*>([\s\S]*?)<\/h\1>/gi, (_m, _n, t) => `\n\n## ${flat(t)}\n\n`)
    .replace(/<img\b[^>]*>/gi, (m) => `\n\n![${decode(m.match(/\balt\s*=\s*"([^"]*)"/i)?.[1] ?? m.match(/\balt\s*=\s*'([^']*)'/i)?.[1] ?? "")}](img)\n\n`)
    .replace(/<table\b[^>]*>([\s\S]*?)<\/table>/gi, (_m, t: string) => `\n\n${[...t.matchAll(/<tr\b[^>]*>([\s\S]*?)<\/tr>/gi)].map((r) => `| ${[...r[1]!.matchAll(/<t[hd]\b[^>]*>([\s\S]*?)<\/t[hd]>/gi)].map((c) => flat(c[1]!).replace(/\|/g, "/")).join(" | ")} |`).join("\n")}\n\n`)
    .replace(/<ol\b[^>]*>([\s\S]*?)<\/ol>/gi, (_m, t: string) => `\n\n${[...t.matchAll(/<li\b[^>]*>([\s\S]*?)<\/li>/gi)].map((x, i) => `${i + 1}. ${flat(x[1]!)}`).join("\n")}\n\n`)
    .replace(/<li\b[^>]*>([\s\S]*?)<\/li>/gi, (_m, t) => `\n- ${flat(t)}\n`)
    .replace(/<br\s*\/?>/gi, "\n")
    .replace(/<\/?(p|div|section|ul|blockquote|pre|figure|figcaption|dl|dt|dd|tr)\b[^>]*>/gi, "\n\n");
  return decode(h.replace(/<[^>]+>/g, "")).replace(/[ \t ]+/g, " ").replace(/\n[ \t]+/g, "\n").replace(/\n{3,}/g, "\n\n").trim();
}
/** One line of text from inside a tag. */
const flat = (t: string) => decode(t.replace(/<br\s*\/?>/gi, " ").replace(/<[^>]+>/g, "")).replace(/\s+/g, " ").trim();
export const htmlToBlocks = (html: string) => markdownToBlocks(htmlToMarkdown(html));

// ---- Word (.docx) ------------------------------------------------------------------------------------------------------
// A .docx is a zip; word/document.xml holds the text. Read with the platform's own inflate (DecompressionStream, in
// every current browser and Node 18+), so no library is needed.
async function inflateRaw(data: Uint8Array): Promise<Uint8Array> {
  const ds = new DecompressionStream("deflate-raw");
  const buf = await new Response(new Blob([data as BlobPart]).stream().pipeThrough(ds)).arrayBuffer();
  return new Uint8Array(buf);
}
/** One file out of a zip, by name, or null. Reads the central directory, so sizes are right even with data descriptors. */
export async function unzipFile(zip: Uint8Array, name: string): Promise<Uint8Array | null> {
  const dv = new DataView(zip.buffer, zip.byteOffset, zip.byteLength);
  let eocd = -1;
  for (let i = zip.length - 22; i >= Math.max(0, zip.length - 65_557); i--) if (dv.getUint32(i, true) === 0x06054b50) { eocd = i; break; }
  if (eocd < 0) return null;
  const count = dv.getUint16(eocd + 10, true); let at = dv.getUint32(eocd + 16, true);
  const dec = new TextDecoder();
  for (let n = 0; n < count && at + 46 <= zip.length; n++) {
    if (dv.getUint32(at, true) !== 0x02014b50) return null;
    const method = dv.getUint16(at + 10, true), size = dv.getUint32(at + 20, true);
    const nameLen = dv.getUint16(at + 28, true), extra = dv.getUint16(at + 30, true), comment = dv.getUint16(at + 32, true), local = dv.getUint32(at + 42, true);
    const fname = dec.decode(zip.subarray(at + 46, at + 46 + nameLen));
    if (fname === name) {
      const start = local + 30 + dv.getUint16(local + 26, true) + dv.getUint16(local + 28, true);
      const raw = zip.subarray(start, start + size);
      return method === 0 ? raw : method === 8 ? inflateRaw(raw) : null;
    }
    at += 46 + nameLen + extra + comment;
  }
  return null;
}
/** word/document.xml to Markdown: Title / Heading 1 → #, Heading 2–6 → ##, numbered or bulleted paragraphs → lists, tables. */
export function docxXmlToMarkdown(xml: string): string {
  const body = xml.match(/<w:body\b[^>]*>([\s\S]*)<\/w:body>/)?.[1] ?? xml;
  const runs = (p: string) => { const ts = [...p.replace(/<w:(tab|br|cr)\/>/g, "<w:t> </w:t>").matchAll(/<w:t(?:\s[^>]*)?>([\s\S]*?)<\/w:t>/g)].map((m) => m[1]!); return decode(ts.join("")).replace(/\s+/g, " ").trim(); };
  const out: string[] = []; let prevList = false;
  for (const m of body.matchAll(/<w:tbl\b[\s\S]*?<\/w:tbl>|<w:p\b[^>]*\/>|<w:p\b[^>]*>[\s\S]*?<\/w:p>/g)) {
    const el = m[0];
    if (el.startsWith("<w:tbl")) {
      const rows = [...el.matchAll(/<w:tr\b[\s\S]*?<\/w:tr>/g)].map((r) => `| ${[...r[0].matchAll(/<w:tc\b[\s\S]*?<\/w:tc>/g)].map((c) => [...c[0].matchAll(/<w:p\b[\s\S]*?<\/w:p>/g)].map((x) => runs(x[0])).join(" ").replace(/\|/g, "/")).join(" | ")} |`);
      out.push("", ...rows, ""); prevList = false; continue;
    }
    const t = runs(el); if (!t) { prevList = false; continue; }
    const style = el.match(/<w:pStyle\s+w:val="([^"]+)"/)?.[1] ?? "";
    const lvl = style.match(/^(?:Heading|heading)\s?(\d)$/)?.[1] ?? el.match(/<w:outlineLvl\s+w:val="(\d)"/)?.[1]?.replace(/^(\d)$/, (d) => String(Number(d) + 1));
    if (/^Title$/i.test(style) || lvl === "1") { out.push("", `# ${t}`, ""); prevList = false; }
    else if (lvl) { out.push("", `## ${t}`, ""); prevList = false; }
    else if (/<w:numPr>/.test(el) || /^List/i.test(style)) { if (!prevList) out.push(""); out.push(`- ${t}`); prevList = true; }
    else { out.push("", t, ""); prevList = false; }
  }
  return out.join("\n").replace(/\n{3,}/g, "\n\n").trim();
}
export async function docxToBlocks(file: ArrayBuffer | Uint8Array): Promise<Block[]> {
  const doc = await unzipFile(file instanceof Uint8Array ? file : new Uint8Array(file), "word/document.xml");
  if (!doc) throw new Error("That file isn't a Word document we can read. Save it as .docx, or paste the text.");
  return markdownToBlocks(docxXmlToMarkdown(new TextDecoder().decode(doc)));
}

/** Any upload: .docx, .md/.markdown, .txt, .html/.htm. Throws a plain-words error for anything else. */
export async function fileToBlocks(name: string, data: ArrayBuffer): Promise<Block[]> {
  const ext = name.toLowerCase().split(".").pop() ?? "";
  if (ext === "docx") return docxToBlocks(data);
  const text = new TextDecoder().decode(data);
  if (ext === "html" || ext === "htm") return htmlToBlocks(text);
  if (ext === "md" || ext === "markdown" || ext === "txt" || ext === "text") return markdownToBlocks(text);
  if (ext === "doc") throw new Error("Old Word files (.doc) can't be read. Save it as .docx, or paste the text.");
  throw new Error("Upload a .docx, .md, .txt or .html file, or paste the text.");
}

/** What the reader at a link gave back: Markdown or text, unless it's HTML. */
export const readerToBlocks = (text: string) => (/<(p|h[1-6]|div|article)\b/i.test(text) ? htmlToBlocks(text) : markdownToBlocks(text));

const words = (blocks: Block[]) => blocks.filter((b) => b.kind !== "image").reduce((n, b) => n + (b.text.match(/[A-Za-z0-9’'$%-]+/g)?.length ?? 0), 0);
/** Cut to `max` characters at a word, with … when cut. */
const cut = (t: string, max: number) => (t.length <= max ? t : `${t.slice(0, max - 1).replace(/\s+\S*$/, "")}…`);

/** The page as the editor wants it: one H1 at the top (the first H1, else the given title, else the first heading or
 *  line), the SEO title from it and a description from the first real paragraph (both editable after). */
export function shapeImport(blocks: Block[], o: { title?: string; description?: string; keyword?: string } = {}): { blocks: Block[]; title: string; meta: string; words: number; sections: number } {
  const bl = blocks.filter((b) => b.text.trim() || b.kind === "image").map((b) => ({ ...b }));
  const h1i = bl.findIndex((b) => b.kind === "h1");
  let title = h1i >= 0 ? bl[h1i]!.text : (o.title?.trim() || bl.find((b) => b.kind === "h2")?.text || "");
  if (h1i >= 0) bl.splice(h1i, 1);
  else if (!o.title?.trim() && bl[0]?.kind === "h2" && bl[0].text === title) bl.shift();
  // Only one H1: any other H1 becomes a section heading.
  bl.forEach((b) => { if (b.kind === "h1") b.kind = "h2"; });
  if (!title) { const first = bl.find((b) => b.kind === "p"); title = first ? cut(first.text.split(/(?<=[.?!])\s/)[0]!, 70) : (o.keyword ? o.keyword.replace(/^./, (c) => c.toUpperCase()) : "Untitled"); }
  title = cut(title.replace(/\s+/g, " ").trim(), 120);
  const para = bl.find((b) => b.kind === "p" && b.text.split(/\s+/).length >= 8) ?? bl.find((b) => b.kind === "p");
  const meta = cut((o.description?.trim() || para?.text || "").replace(/\s+/g, " "), 160);
  const out: Block[] = [{ id: uid(), kind: "h1", text: title }, ...bl];
  return { blocks: out, title, meta, words: words(out), sections: out.filter((b) => b.kind === "h2").length };
}
