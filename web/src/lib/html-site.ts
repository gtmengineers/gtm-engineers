// Publishing to a plain HTML website in GitHub (no blog engine: one folder per page, each with an index.html). We copy
// one of their own pages as the template, so the new page keeps their header, menu, footer, styles and scripts, and
// only the title, description, canonical link and article body change. .

const SKIP = /(^|\/)(node_modules|\.github|vendor|dist|build|\.next|admin|api|components|server|scripts|supabase|assets|cloud-infra|js|css|images?|fonts?)(\/|$)/i;
const NOT_PAGE = /(^|\/)(404|500|thank-?you|login|signup|admin|dashboard|privacy|terms|cookie)/i;
const BLOGGY = [/(^|\/)blog(\/|$)/i, /(^|\/)(posts|articles|insights)(\/|$)/i, /(^|\/)(resources|news|guides|learn|knowledge|updates|stories)(\/|$)/i];

export type HtmlFolder = { folder: string; count: number; preferred: number; pages: string[] };

/** Page files of a plain HTML site: "x/index.html" or "x.html", outside code and asset folders. */
export const htmlPages = (paths: string[]) => paths.filter((p) => /\.html?$/i.test(p) && !SKIP.test(p) && !NOT_PAGE.test(p));

/** A plain HTML site: an index.html at the top and at least 3 pages, and no Markdown posts (the caller checks that). */
export function isHtmlSite(paths: string[]): boolean {
  return paths.some((p) => /^(index\.html?|public\/index\.html?)$/i.test(p)) && htmlPages(paths).length >= 3;
}

/** Folders that hold pages as "folder/slug/index.html", blog-like names first, then the most pages. "" = the top. */
export function htmlFolders(paths: string[]): HtmlFolder[] {
  const by = new Map<string, string[]>();
  for (const p of htmlPages(paths)) {
    const m = /^(?:(.*)\/)?([^/]+)\/index\.html?$/i.exec(p);
    if (!m) continue;
    const folder = m[1] ?? "";
    by.set(folder, [...(by.get(folder) ?? []), p]);
  }
  return [...by.entries()].map(([folder, pages]) => {
    const i = BLOGGY.findIndex((r) => r.test(folder));
    return { folder, count: pages.length, preferred: i < 0 ? (folder ? 8 : 9) : i, pages };
  }).sort((a, b) => a.preferred - b.preferred || b.count - a.count || a.folder.localeCompare(b.folder));
}

/** Where a new page goes: "folder/slug/index.html" (served as /folder/slug/). */
export const htmlPagePath = (folder: string, slug: string) => [folder.replace(/^\/+|\/+$/g, ""), slug, "index.html"].filter(Boolean).join("/");

/** The file that serves a URL path on their site ("/sharepoint-solutions/" → "sharepoint-solutions/index.html"). */
export function fileForUrl(urlPath: string, paths: string[]): string | null {
  const clean = urlPath.replace(/^https?:\/\/[^/]+/i, "").replace(/[?#].*$/, "").replace(/^\/+|\/+$/g, "");
  const tries = clean ? [`${clean}/index.html`, `${clean}.html`, `${clean}/index.htm`, `public/${clean}/index.html`, `public/${clean}.html`] : ["index.html", "public/index.html"];
  const have = new Set(paths);
  return tries.find((t) => have.has(t)) ?? null;
}

/** The public address of a page file ("resources/x/index.html" → "/resources/x/"). */
export const urlForFile = (path: string) => "/" + path.replace(/^public\//, "").replace(/(^|\/)index\.html?$/i, "$1").replace(/\.html?$/i, "");

// ---- the page's head --------------------------------------------------------------------------------------------------

const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/** Tags added just before </head>, indented like the head's other tags, with </head> keeping its own indentation
 *  (PR #1 of our test repo lost both, 1 Dec). */
export function addToHead(html: string, add: string): string {
  const m = /(\n?)([ \t]*)<\/head>/i.exec(html);
  if (!m || !add) return html;
  const [, nl, close] = m as unknown as [string, string, string];
  const before = html.slice(0, m.index), after = html.slice(m.index + m[0].length);
  // Written on one line (no line break before </head>): as before, the tags then </head> on the next line.
  if (!nl) return `${before}${close}${add}\n</head>${after}`;
  const child = /\n([ \t]*)<(?:meta|title|link|script|style)\b/i.exec(before.slice(Math.max(0, before.search(/<head\b/i))))?.[1] ?? close;
  const lines = add.split("\n").map((l) => (l.trim() ? child + l.replace(/^[ \t]+/, "") : l)).join("\n");
  return `${before}\n${lines}\n${close}</head>${after}`;
}

/** Set a <meta>/<link> tag's value when the template has it; add it before </head> when it doesn't. */
function setTag(html: string, find: RegExp, attr: "content" | "href", value: string, add: string): string {
  if (find.test(html)) return html.replace(find, (tag) => (new RegExp(`\\b${attr}\\s*=`, "i").test(tag) ? tag.replace(new RegExp(`(\\b${attr}\\s*=\\s*)(["'])[\\s\\S]*?\\2`, "i"), `$1"${esc(value)}"`) : tag.replace(/\s*\/?>$/, ` ${attr}="${esc(value)}">`)));
  return addToHead(html, add);
}

export type HeadInfo = { title: string; meta: string; canonical: string; schema?: object[]; /** Day published (YYYY-MM-DD). */ day?: string; keywords?: string; /** The template's share picture shows another post: drop it. */ dropImage?: boolean };

/** Their head, with our title, description, canonical, social tags and Article schema. Everything else stays theirs. */
export function setHead(html: string, h: HeadInfo): string {
  let out = /<title[^>]*>[\s\S]*?<\/title>/i.test(html) ? html.replace(/<title[^>]*>[\s\S]*?<\/title>/i, `<title>${esc(h.title)}</title>`) : addToHead(html, `<title>${esc(h.title)}</title>`);
  out = setTag(out, /<meta\b[^>]*\bname\s*=\s*["']description["'][^>]*>/i, "content", h.meta, `<meta name="description" content="${esc(h.meta)}">`);
  out = setTag(out, /<link\b[^>]*\brel\s*=\s*["']canonical["'][^>]*>/i, "href", h.canonical, `<link rel="canonical" href="${esc(h.canonical)}">`);
  for (const [k, v] of [["og:title", h.title], ["og:description", h.meta], ["og:url", h.canonical], ["twitter:title", h.title], ["twitter:description", h.meta]] as const) {
    const re = new RegExp(`<meta\\b[^>]*\\b(?:property|name)\\s*=\\s*["']${k}["'][^>]*>`, "i");
    if (re.test(out)) out = setTag(out, re, "content", v, "");
  }
  if (h.day) { const re = /<meta\b[^>]*\bproperty\s*=\s*["']article:(?:published|modified)_time["'][^>]*>/gi; out = out.replace(re, (t) => t.replace(/\bcontent\s*=\s*(["'])[^"']*\1/i, `content="${h.day}T00:00:00.000Z"`)); }
  if (h.keywords !== undefined) { const re = /<meta\b[^>]*\bname\s*=\s*["']keywords["'][^>]*>/i; if (re.test(out)) out = h.keywords ? setTag(out, re, "content", h.keywords, "") : out.replace(new RegExp(`[ \\t]*${re.source}[ \\t]*\\n?`, "i"), ""); }
  if (h.dropImage) out = out.replace(/[ \t]*<meta\b[^>]*\b(?:property|name)\s*=\s*["'](?:og:image|twitter:image)(?::[\w]+)?["'][^>]*>[ \t]*\n?/gi, "");
  // Their own page's Article/BlogPosting schema describes that page: drop it; ours goes in its place.
  out = out.replace(/[ \t]*<script\b[^>]*application\/ld\+json[^>]*>([\s\S]*?)<\/script>[ \t]*\n?/gi, (all, body: string) => (/"@type"\s*:\s*"(Article|BlogPosting|NewsArticle|FAQPage|HowTo)"/.test(body) ? "" : all));
  if (h.schema?.length) out = addToHead(out, h.schema.map((x) => `<script type="application/ld+json">${JSON.stringify(x).replace(/</g, "\\u003c")}</script>`).join("\n"));
  return out;
}

// ---- sitemap ------------------------------------------------------------------------------------------------------------

/** Their sitemap with the page's address added (or its date moved on when it's already there). Null when unchanged. */
export function addToSitemap(xml: string, loc: string, day: string): string | null {
  if (!/<urlset\b/i.test(xml)) return null;
  const norm = (u: string) => u.replace(/\/+$/, "");
  const entries = [...xml.matchAll(/<url>[\s\S]*?<\/url>/gi)].map((m) => m[0]);
  const hit = entries.find((e) => norm((/<loc>\s*([^<]+?)\s*<\/loc>/i.exec(e) ?? [])[1] ?? "") === norm(loc));
  if (hit) {
    if (!/<lastmod>/i.test(hit)) return null;
    const next = hit.replace(/<lastmod>[^<]*<\/lastmod>/i, `<lastmod>${day}</lastmod>`);
    return next === hit ? null : xml.replace(hit, next);
  }
  // Written the way their entries are: same indentation, lastmod only when they use it, their trailing slash habit.
  const sample = entries[entries.length - 1] ?? "";
  const indent = (/\n([ \t]*)<url>/.exec(xml) ?? ["", "  "])[1]!;
  const inner = (/<url>\s*\n([ \t]*)</.exec(sample) ?? ["", `${indent}  `])[1]!;
  const slash = entries.length && entries.filter((e) => /\/\s*<\/loc>/.test(e)).length > entries.length / 2;
  const url = slash ? loc.replace(/\/?$/, "/") : loc.replace(/\/+$/, "") || loc;
  const lines = [`<url>`, `${inner}<loc>${esc(url)}</loc>`, ...(/<lastmod>/i.test(sample) || !entries.length ? [`${inner}<lastmod>${day}</lastmod>`] : []), `${indent}</url>`];
  return xml.replace(/\s*<\/urlset>/i, `\n${indent}${lines.join("\n")}\n</urlset>`);
}

// ---- the page's body ----------------------------------------------------------------------------------------------------

export type El = { start: number; innerStart: number; innerEnd: number; end: number; tag: string; open: string };

/** The element whose opening tag matches `open` (searched from `from`), with its matching close tag. Counts nested tags
 *  of the same name, so it works on hand-written HTML that closes what it opens. */
export function findEl(html: string, open: RegExp, from = 0): El | null {
  const re = new RegExp(open.source, open.flags.includes("g") ? open.flags : open.flags + "g");
  re.lastIndex = from;
  const m = re.exec(html);
  if (!m) return null;
  const tag = /^<([a-zA-Z][\w-]*)/.exec(m[0])?.[1]?.toLowerCase();
  if (!tag) return null;
  const innerStart = m.index + m[0].length;
  const scan = new RegExp(`<(/?)${tag}\\b[^>]*>`, "gi");
  scan.lastIndex = innerStart;
  let depth = 1, t: RegExpExecArray | null;
  while ((t = scan.exec(html))) {
    if (t[1]) depth--; else if (!/\/>$/.test(t[0])) depth++;
    if (depth === 0) return { start: m.index, innerStart, innerEnd: t.index, end: t.index + t[0].length, tag, open: m[0] };
  }
  return null;
}
const splice = (s: string, a: number, b: number, mid: string) => s.slice(0, a) + mid + s.slice(b);

/** The page's main content area: <main>, else <article>. */
export const mainOf = (html: string) => findEl(html, /<main\b[^>]*>/i) ?? findEl(html, /<article\b[^>]*>/i);

const BODY = /<(div|section|article)\b[^>]*\bclass\s*=\s*["'][^"']*\b(?:[\w-]*(?:post|article|blog|entry)[-_](?:body|content)|prose|rich-text|richtext)\b[^"']*["'][^>]*>/i;

/** Their article frame with our title and body: the H1 gets our title, the body box gets our body, the hero picture goes
 *  (it shows the template post's image), and figures/tables take the classes their own posts use. Null = no article
 *  frame to fill (a designed landing page, not a post). */
export function fillArticle(main: string, o: { title: string; body: string }): string | null {
  const body = findEl(main, BODY);
  if (!body) return null;
  // Before the body: our title in their H1, and their hero picture dropped (it belongs to the template post).
  let before = main.slice(0, body.start);
  const h1 = findEl(before, /<h1\b[^>]*>/i);
  if (h1) before = splice(before, h1.innerStart, h1.innerEnd, esc(o.title));
  for (let f = findEl(before, /<figure\b[^>]*>/i); f; f = findEl(before, /<figure\b[^>]*>/i)) before = splice(before, f.start, f.end, "").replace(/\n[ \t]*\n[ \t]*\n/g, "\n\n");
  const theirs = main.slice(body.innerStart, body.innerEnd);
  return before + main.slice(body.start, body.innerStart) + `\n${styleLike(o.body, theirs)}\n` + main.slice(body.innerEnd);
}

/** Our body written with their classes: their figure class, and their table wrapper + table class. */
export function styleLike(ours: string, theirs: string): string {
  let out = ours;
  const fig = /<figure\b[^>]*\bclass\s*=\s*["']([^"']+)["']/i.exec(theirs)?.[1];
  if (fig) out = out.replace(/<figure>/g, `<figure class="${fig}">`);
  const wrap = /<div\b[^>]*\bclass\s*=\s*["']([^"']+)["'][^>]*>\s*<table\b[^>]*?(?:\bclass\s*=\s*["']([^"']+)["'])?[^>]*>/i.exec(theirs);
  const tcls = wrap?.[2] ?? /<table\b[^>]*\bclass\s*=\s*["']([^"']+)["']/i.exec(theirs)?.[1];
  out = out.replace(/<table>([\s\S]*?)<\/table>/g, (_, inner) => `${wrap ? `<div class="${wrap[1]}">` : ""}<table${tcls ? ` class="${tcls}"` : ""}>${inner}</table>${wrap ? "</div>" : ""}`);
  return out;
}

/** Relative links in a page moved from one folder to another ("../../x.css" stays pointing at the same file). */
export function rebase(html: string, fromDir: string, toDir: string): string {
  if (fromDir === toDir) return html;
  const up = (d: string) => d.split("/").filter(Boolean);
  return html.replace(/\b(href|src)\s*=\s*(["'])(\.{1,2}\/[^"']*)\2/gi, (all, attr, q, rel: string) => {
    const parts = [...up(fromDir)];
    for (const seg of rel.split("/")) { if (seg === "..") parts.pop(); else if (seg !== ".") parts.push(seg); }
    const target = parts.join("/");
    const depth = up(toDir).length;
    return `${attr}=${q}${depth ? "../".repeat(depth) : "./"}${target}${q}`;
  });
}

/** The template's stylesheets that a page is missing (the blog styles for an article put into a service page). */
export function addStyles(page: string, template: string, templateDir: string, pageDir: string): string {
  const have = new Set([...page.matchAll(/<link\b[^>]*rel\s*=\s*["']stylesheet["'][^>]*>/gi)].map((m) => (/href\s*=\s*["']([^"']+)/i.exec(m[0])?.[1] ?? "").split("/").pop()));
  const add = [...template.matchAll(/<link\b[^>]*rel\s*=\s*["']stylesheet["'][^>]*>/gi)].map((m) => m[0]).filter((t) => !have.has((/href\s*=\s*["']([^"']+)/i.exec(t)?.[1] ?? "").split("/").pop()));
  return add.length ? addToHead(page, rebase(add.join("\n"), templateDir, pageDir)) : page;
}

/** The body tag's class swapped for the template's (their CSS often hangs page styles on it). */
export const bodyClassLike = (page: string, template: string) => {
  const cls = /<body\b[^>]*\bclass\s*=\s*["']([^"']*)["']/i.exec(template)?.[1];
  return cls === undefined ? page : page.replace(/<body\b[^>]*>/i, (tag) => (/\bclass\s*=/.test(tag) ? tag.replace(/\bclass\s*=\s*["'][^"']*["']/i, `class="${cls}"`) : tag.replace(/>$/, ` class="${cls}">`)));
};

// ---- routing (clean addresses) ------------------------------------------------------------------------------------------

/** Every routing entry that points at the template post, copied for the new post: Vercel redirects/rewrites and a
 *  clean-URL map, whatever their shape. Strings get the template's slug swapped for ours. Null when nothing changes. */
export function cloneRoutes(json: string, oldSlug: string, newSlug: string): string | null {
  let data: any;
  try { data = JSON.parse(json); } catch { return null; }
  const seg = new RegExp(`(^|/)${oldSlug.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?=/|\\.html?$|$)`, "g");
  const hits = (v: unknown): boolean => typeof v === "string" ? new RegExp(seg.source).test(v) : !!v && typeof v === "object" && Object.values(v).some(hits);
  const swap = (v: any): any => typeof v === "string" ? v.replace(seg, `$1${newSlug}`) : Array.isArray(v) ? v.map(swap) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, swap(x)])) : v;
  let changed = false;
  const grow = (list: any[]) => {
    const mine = list.filter(hits);
    if (!mine.length) return list;
    const copies = mine.map(swap).filter((c) => !list.some((x) => JSON.stringify(x) === JSON.stringify(c)));
    if (!copies.length) return list;
    changed = true;
    const at = list.lastIndexOf(mine[mine.length - 1]) + 1;
    return [...list.slice(0, at), ...copies, ...list.slice(at)];
  };
  if (Array.isArray(data)) data = grow(data);
  else for (const k of ["redirects", "rewrites", "routes"]) if (Array.isArray(data?.[k])) data[k] = grow(data[k]);
  return changed ? JSON.stringify(data, null, /\n\t/.test(json) ? "\t" : (/\n( +)\S/.exec(json)?.[1] ?? "  ")) + (json.endsWith("\n") ? "\n" : "") : null;
}

/** The file that serves a public address: through Vercel rewrites or a clean-URL map, else the plain folder path. */
export function resolveFile(urlPath: string, paths: string[], vercel?: any, map?: any): string | null {
  const clean = "/" + urlPath.replace(/^https?:\/\/[^/]+/i, "").replace(/[?#].*$/, "").replace(/^\/+|\/+$/g, "");
  const same = (a: unknown) => typeof a === "string" && a.replace(/\/+$/, "") === clean.replace(/\/+$/, "");
  const asFile = (d: string) => fileForUrl(d, paths) ?? (paths.includes(d.replace(/^\//, "")) ? d.replace(/^\//, "") : null);
  for (const r of Array.isArray(vercel?.rewrites) ? vercel.rewrites : []) if (same(r?.source) && typeof r.destination === "string") { const f = asFile(r.destination); if (f) return f; }
  for (const r of Array.isArray(map) ? map : []) if ((same(r?.newUrl) || same(r?.oldUrl)) && typeof r.source === "string") { const f = asFile(r.source); if (f) return f; }
  return fileForUrl(clean, paths);
}

// ---- category ---------------------------------------------------------------------------------------------------------

export type Category = { label: string; key?: string };
/** The category label and data-category a post shows ("Cybersecurity" / "cybersecurity"), when its frame has one. */
export function categoryOf(html: string): Category | null {
  const label = /<(?:p|span|div|a)\b[^>]*\bclass\s*=\s*["'][^"']*\b[\w-]*(?:cat|category)\b[^"']*["'][^>]*>([^<]{1,40})</i.exec(html)?.[1]?.trim();
  if (!label) return null;
  const key = /\bdata-category\s*=\s*["']([^"']+)["']/i.exec(html)?.[1];
  return { label, ...(key ? { key } : {}) };
}
/** Of the categories their posts use, the one this article is most about (words of the label found in the title and
 *  body; the title counts 3×). Null when none of them shows up (the template's label is then dropped: dropCategory). */
export function pickCategory(cats: Category[], title: string, body: string): Category | null {
  const text = `${title} ${title} ${title} ${body.replace(/<[^>]+>/g, " ")}`.toLowerCase();
  let best: { c: Category; n: number } | null = null;
  for (const c of cats) {
    const words = c.label.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 3);
    const n = words.reduce((k, w) => k + (text.match(new RegExp(`\\b${w.slice(0, Math.max(5, w.length - 2))}`, "g"))?.length ?? 0), 0);
    if (n && (!best || n > best.n)) best = { c, n };
  }
  return best?.c ?? null;
}
/** The article frame showing `to` instead of `from`. */
export function setCategory(html: string, from: Category, to: Category): string {
  let out = html.replace(new RegExp(`(<(?:p|span|div|a)\\b[^>]*\\bclass\\s*=\\s*["'][^"']*\\b[\\w-]*(?:cat|category)\\b[^"']*["'][^>]*>)\\s*${from.label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}\\s*<`, "i"), `$1${to.label.replace(/[<>]/g, "")}<`);
  if (from.key && to.key) out = out.replace(new RegExp(`(\\bdata-category\\s*=\\s*["'])${from.key}(["'])`, "i"), `$1${to.key}$2`);
  return out;
}
/** The article frame with no category: the label element and data-category go (none of theirs fits this article, and
 *  the template post's own would be wrong). */
export function dropCategory(html: string, from: Category): string {
  const label = from.label.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  let out = html.replace(new RegExp(`[ \\t]*<(p|span|div|a)\\b[^>]*\\bclass\\s*=\\s*["'][^"']*\\b[\\w-]*(?:cat|category)\\b[^"']*["'][^>]*>\\s*${label}\\s*<\\/\\1>[ \\t]*\\n?`, "i"), "");
  if (from.key) out = out.replace(new RegExp(`\\s+data-category\\s*=\\s*["']${from.key.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}["']`, "i"), "");
  return out;
}
