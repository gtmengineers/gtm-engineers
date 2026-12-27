// A page's blocks as Markdown and HTML. One converter for Export (Copy, Download HTML / Markdown) and for
// live publishing (a GitHub pull request, a Webflow CMS item). Pure: no store, no browser, no server.
import type { Block } from "./types";

export type Link = { url: string; anchor: string; placed?: boolean };
export type Proof = { fact: string; sourceId: string };
export type ProofSource = { id: string; label: string };
/** Where an article image sits next to the post when it's committed or downloaded: images/<slug>.png. */
export const imagePath = (img: { file: string; key: string }) => `images/${(img.file || "image").replace(/[^a-z0-9-]/g, "-").slice(0, 60)}.${img.key.split(".").pop() === "jpg" ? "jpg" : img.key.split(".").pop() === "webp" ? "webp" : "png"}`;
export type DocOpts = {
  /** Where an image is served from in HTML (Webflow takes a public link); default: next to the post. */
  imageUrl?: (img: { key: string; file: string }) => string;
  /** The outline's internal links: placed ones go into the page; "Related: …" lines take any of them. */
  links?: Link[];
  /** Where a block's customer result came from, kept as an HTML comment for the team (never shown to visitors). */
  sourceOf?: (b: Block) => string | undefined;
  /** Leave the H1 out of the body (when the site's template prints the title itself, e.g. a Webflow item's name). */
  dropH1?: boolean;
  /** Leave out editor notes (video and image placeholders, source comments): for CMS fields that would show them. */
  clean?: boolean;
};
export type PageDoc = { title: string; meta: string; slug: string; blocks: Block[] };

export const esc = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
export const faqPairs = (t: string) => t.split(/\n\s*\n/).map((x) => { const [q, ...a] = x.split("\n"); return { q: (q ?? "").replace(/^Q:\s*/, "").trim(), a: a.join(" ").replace(/^A:\s*/, "").trim() }; }).filter((x) => x.q);
/** "contract renewal checklist" → "contract-renewal-checklist" (URL-safe, lower case). */
/** A title as an address: plain a-z where it's in Latin letters, else its own letters ("合同续签"). The server's twin
 *  is `slug_for` in crates/areas/src/search/publish.rs. */
export const slugFor = (s: string) => {
  const t = s.toLowerCase().normalize("NFKD").replace(/[\u0300-\u036f]/g, "").normalize("NFC");
  const own = /(?!\p{Script=Latin})\p{L}/u.test(t);
  return [...t.replace(own ? /[^\p{L}\p{M}\p{N}]+/gu : /[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "")].slice(0, 80).join("").replace(/-+$/, "") || "page";
};

/** Which proof item a block quotes, and the file or link it came from. */
export function proofSourceOf(b: Block, proof: Proof[], sources: ProofSource[]): string | undefined {
  if (b.source) return b.source;
  const ex = proof.find((x) => b.text.includes(x.fact.replace(/\.$/, "")));
  return ex ? sources.find((x) => x.id === ex.sourceId)?.label : undefined;
}

const linksFor = (b: Block, links: Link[]) => (b.text.startsWith("Related: ") ? links : links.filter((l) => l.placed));
/** Link each anchor once across the page (first match wins). */
export function linker(links: Link[], wrap: (anchor: string, url: string) => string) {
  const used = new Set<string>();
  return (t: string, b: Block) => linksFor(b, links).reduce((acc, l) => { if (used.has(l.url) || !l.anchor || !acc.includes(l.anchor)) return acc; used.add(l.url); return acc.replace(l.anchor, wrap(l.anchor, l.url)); }, t);
}
export const tableRows = (t: string) => t.split("\n").map((r) => r.trim()).filter((r) => r.startsWith("|") && !/^\|\s*:?-/.test(r)).map((r) => r.split("|").slice(1, -1).map((c) => c.trim()));
const listItems = (t: string) => t.split("\n").map((l) => l.trim()).filter(Boolean);
const ordered = (items: string[]) => items.length > 0 && items.every((l) => /^\d+[.)]\s/.test(l));
/** A list item without its own mark ("1.", "-", "•"); "**bold**" keeps its stars. */
export const bare = (l: string) => l.replace(/^(?:\d+[.)]|[-•])\s*|^\*\s+/, "");
/** A list block as Markdown: bullets stay bullets, numbered steps stay numbered. `item`: what else happens to each. */
export const listMarkdown = (t: string, item: (x: string) => string = (x) => x) => { const it = listItems(t); const num = ordered(it); return it.map((l, i) => `${num ? `${i + 1}.` : "-"} ${item(bare(l))}`).join("\n"); };

/** The body as Markdown: real tables, FAQ as H3 questions, the same internal links as the HTML. */
export function blocksToMarkdown(blocks: Block[], o: DocOpts = {}): string {
  const link = linker(o.links ?? [], (a, u) => `[${a}](${u})`);
  return blocks.map((b) => {
    if (b.kind === "h1") return o.dropH1 ? "" : `# ${b.text}`;
    if (b.kind === "h2") return `## ${b.text}`;
    if (b.kind === "faq") return faqPairs(b.text).map((x) => `### ${x.q}\n\n${x.a}`).join("\n\n");
    if (b.kind === "video") return o.clean ? "" : `<!-- Embed your video here: ${b.text.replace(/^Video:\s*/, "")} -->`;
    if (b.kind === "image") return b.img ? `![${b.img.alt.replace(/[[\]]/g, "")}](${imagePath(b.img)})${b.img.caption ? `\n*${b.img.caption}*` : ""}` : o.clean ? "" : `<!-- Add your image here: ${b.text} -->`;
    if (b.kind === "table") { const rows = tableRows(b.text); if (!rows.length) return b.text; const w = rows[0]!.length; return [`| ${rows[0]!.join(" | ")} |`, `| ${Array(w).fill("---").join(" | ")} |`, ...rows.slice(1).map((r) => `| ${r.join(" | ")} |`)].join("\n"); }
    if (b.kind === "list") return listMarkdown(b.text, (x) => link(x, b));
    if (!b.text.trim()) return "";
    const src = o.clean ? undefined : o.sourceOf?.(b);
    return `${link(b.text, b)}${src ? `\n<!-- Source: ${src} -->` : ""}`;
  }).filter(Boolean).join("\n\n");
}

/** The body as HTML (no <html>/<head>): what a CMS rich-text field or "Copy for your editor" takes. */
export function blocksToHtml(blocks: Block[], o: DocOpts = {}): string {
  const link = linker(o.links ?? [], (a, u) => `<a href="${esc(u)}">${a}</a>`);
  return blocks.map((b) => {
    if (b.kind === "h1") return o.dropH1 ? "" : `<h1>${esc(b.text)}</h1>`;
    if (b.kind === "h2") return `<h2>${esc(b.text)}</h2>`;
    if (b.kind === "list") { const it = listItems(b.text); const tag = ordered(it) ? "ol" : "ul"; return `<${tag}>${it.map((l) => `<li>${link(esc(bare(l)), b)}</li>`).join("")}</${tag}>`; }
    if (b.kind === "table") { const rows = tableRows(b.text); if (!rows.length) return `<p>${esc(b.text)}</p>`; return `<table><thead><tr>${rows[0]!.map((c) => `<th>${esc(c)}</th>`).join("")}</tr></thead><tbody>${rows.slice(1).map((r) => `<tr>${r.map((c) => `<td>${esc(c)}</td>`).join("")}</tr>`).join("")}</tbody></table>`; }
    if (b.kind === "faq") return faqPairs(b.text).map((x) => `<h3>${esc(x.q)}</h3>\n<p>${esc(x.a)}</p>`).join("\n");
    if (b.kind === "video") return o.clean ? "" : `<!-- Embed your video here: ${esc(b.text.replace(/^Video:\s*/, ""))} -->`;
    if (b.kind === "image") return b.img ? `<figure><img src="${esc(o.imageUrl?.(b.img) ?? imagePath(b.img))}" alt="${esc(b.img.alt)}">${b.img.caption ? `<figcaption>${esc(b.img.caption)}</figcaption>` : ""}</figure>` : o.clean ? "" : `<figure><!-- Add your image here --><img src="" alt="${esc(b.text)}"></figure>`;
    if (!b.text.trim()) return "";
    const src = o.clean ? undefined : o.sourceOf?.(b);
    return `<p>${link(esc(b.text), b)}</p>${src ? `<!-- Source: ${esc(src)} -->` : ""}`;
  }).filter(Boolean).join("\n");
}

/** YAML front matter: title, description (the meta description) and slug, quoted so any punctuation is safe. */
export function frontMatter(d: { title: string; meta: string; slug: string }): string {
  return `---\ntitle: ${JSON.stringify(d.title)}\ndescription: ${JSON.stringify(d.meta)}\nslug: ${JSON.stringify(d.slug)}\n---\n`;
}

/** How their posts start (pipeline/search/publish-detect.ts): front-matter keys in order, each with an example value. */
export type LearnedFm = { keys: Record<string, string>; style?: "yaml" | "toml" };

const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const p2 = (n: number) => String(n).padStart(2, "0");
/** Today written the way their example date is written (UTC). */
export function dateLike(example: string, now = new Date()): string {
  const ex = example.trim().replace(/^["']|["']$/g, "");
  const ymd = `${now.getUTCFullYear()}-${p2(now.getUTCMonth() + 1)}-${p2(now.getUTCDate())}`;
  const hms = `${p2(now.getUTCHours())}:${p2(now.getUTCMinutes())}`;
  if (/^\d{4}-\d{2}-\d{2}T[\d:.]+Z$/.test(ex)) return /\.\d+Z$/.test(ex) ? now.toISOString() : now.toISOString().replace(/\.\d+Z$/, "Z");
  if (/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2})?[+-]\d{2}:?\d{2}$/.test(ex)) return `${ymd}T${hms}${/T\d{2}:\d{2}:\d{2}/.test(ex) ? ":00" : ""}${/:\d{2}$/.test(ex) ? "+00:00" : "+0000"}`;
  if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}/.test(ex)) return `${ymd} ${hms}${/ \d{2}:\d{2}:\d{2}/.test(ex) ? ":00" : ""}${/ [+-]\d{4}$/.test(ex) ? " +0000" : ""}`;
  if (/^\d{4}\/\d{2}\/\d{2}$/.test(ex)) return ymd.replace(/-/g, "/");
  const m = /^([A-Z][a-z]+)\.? (\d{1,2}), \d{4}$/.exec(ex);
  if (m) { const name = MONTHS[now.getUTCMonth()]!; return `${MONTHS.includes(m[1]!) ? name : name.slice(0, 3)} ${now.getUTCDate()}, ${now.getUTCFullYear()}`; }
  return ymd;
}

const quoted = (v: string) => /^["']/.test(v.trim());
/** Front matter in their own keys and styles: title, description or excerpt, the date as they write it, tags [], the
 *  draft: false only if they use it; never an author (they set that on their site). Keys we can't fill (images, ids) are left out.
 *  With nothing learned it's the plain title/description/slug block. */
export function learnedFrontMatter(d: { title: string; meta: string; slug: string }, fm?: LearnedFm, now = new Date()): string {
  const keys = Object.entries(fm?.keys ?? {});
  if (!keys.length) return frontMatter(d);
  const toml = fm?.style === "toml";
  const line = (k: string, v: string) => (toml ? `${k} = ${v}` : `${k}: ${v}`);
  const out: string[] = [];
  if (!keys.some(([k]) => /^title$/i.test(k))) out.push(line("title", JSON.stringify(d.title)));
  for (const [k, ex] of keys) {
    if (/^title$/i.test(k)) out.push(line(k, JSON.stringify(d.title)));
    else if (/^(description|excerpt|summary|meta_?description|metaDescription|seo_?description)$/i.test(k)) out.push(line(k, JSON.stringify(d.meta)));
    else if (/^(date|pubDate|publishDate|published_?at|publishedAt|date_published|created_?at|createdAt|updated|updated_?at|updatedAt|lastmod|modified|last_?modified|lastUpdated|updatedDate)$/i.test(k)) {
      const v = dateLike(ex, now); out.push(line(k, toml && !/^\d{4}-\d{2}-\d{2}/.test(v) ? JSON.stringify(v) : quoted(ex) ? JSON.stringify(v) : v));
    }
    else if (/^slug$/i.test(k)) out.push(line(k, JSON.stringify(d.slug)));
    else if (/^(tags|categories|keywords|topics)$/i.test(k)) out.push(line(k, "[]"));
    // Author is left out: copying the newest post's author would credit a real person with a page they didn't write.
    else if (/^draft$/i.test(k)) out.push(line(k, "false"));
    else if (/^published$/i.test(k) && /^(true|false)$/i.test(ex)) out.push(line(k, "true"));
    else if (/^(layout|type|lang|language|locale)$/i.test(k) && ex && !/^[{|>[]/.test(ex)) out.push(line(k, ex));
  }
  const fence = toml ? "+++" : "---";
  return `${fence}\n${out.join("\n")}\n${fence}\n`;
}

/** Where a new post goes in their repository: `folder/slug.ext`, `folder/YYYY-MM-DD-slug.ext` or `folder/slug/index.ext`. */
export function postPath(t: { folder?: string; ext?: string; filename?: "date-slug" | "slug" | "slug/index" }, slug: string, now = new Date()): string {
  const ext = (t.ext || "md").replace(/^\./, "");
  const name = t.filename === "date-slug" ? `${now.toISOString().slice(0, 10)}-${slug}.${ext}` : t.filename === "slug/index" ? `${slug}/index.${ext}` : `${slug}.${ext}`;
  return [(t.folder ?? "").replace(/^\/+|\/+$/g, ""), name].filter(Boolean).join("/");
}

/** The Markdown file we download or commit: front matter, then the body. `fm` writes it the way their posts are written. */
export function pageToMarkdown(d: PageDoc, o: DocOpts & { fm?: LearnedFm; now?: Date } = {}): string {
  return `${o.fm ? learnedFrontMatter(d, o.fm, o.now) : frontMatter(d)}\n${blocksToMarkdown(d.blocks, o)}\n`;
}

/** A full HTML document: title, description and schema in the head, the body from the blocks. */
export function pageToHtml(d: PageDoc, o: DocOpts & { schema?: object[] } = {}): string {
  return `<!doctype html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n<title>${esc(d.title)}</title>\n<meta name="description" content="${esc(d.meta)}">\n${(o.schema ?? []).map((x) => `<script type="application/ld+json">${JSON.stringify(x).replace(/</g, "\\u003c")}</script>`).join("\n")}\n</head>\n<body>\n${blocksToHtml(d.blocks, o)}\n</body>\n</html>\n`;
}

/** Article (or SoftwareApplication for product pages) plus FAQPage when the page has an FAQ. */
export function pageSchema(d: PageDoc, o: { product?: boolean; company?: string }): object[] {
  const faq = d.blocks.filter((b) => b.kind === "faq").flatMap((b) => faqPairs(b.text));
  return [
    o.product ? { "@context": "https://schema.org", "@type": "SoftwareApplication", name: o.company, applicationCategory: "BusinessApplication", description: d.meta }
      : { "@context": "https://schema.org", "@type": "Article", headline: d.title, description: d.meta, author: { "@type": "Organization", name: o.company } },
    ...(faq.length ? [{ "@context": "https://schema.org", "@type": "FAQPage", mainEntity: faq.map((x) => ({ "@type": "Question", name: x.q, acceptedAnswer: { "@type": "Answer", text: x.a } })) }] : []),
  ];
}
