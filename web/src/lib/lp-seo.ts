// Website-ready pages. Pure helpers shared by the server (snapshot compile, the edge files, sitemaps) and the editor
// (Search & sharing panel previews, domain set-up card):
//   • where a page lives: `pageUrl(site, slug)` → https://go.theirsite.com/<slug> or
//     https://theirsite.com/<path>/<slug>;
//   • whether it shows on Google: `showsOnGoogle()` (only Base / audience pages on the customer's own domain, never
//     company pages, tag-filled pages or previews; the page's toggle can turn it off);
//   • the head tags: robots, canonical, link preview (Open Graph + Twitter card), JSON-LD (Organization + WebPage,
//     FAQPage when the page has questions, BreadcrumbList under a path) → `seoHead()`;
//   • `checkJsonLd()`: the schema.org shape each node must have (the website check runs it on every page it serves);
//   • sitemap.xml / robots.txt text, and the reverse-proxy snippets for "your own domain at a path".
// No imports from the renderer (it imports this file).
import type { Section } from "./lp";

/** Where a company's pages live: a subdomain (go.theirsite.com, prefix "") or a path on their site (theirsite.com/resources). */
export type LpSite = { host: string; prefix: string };
export type ShareImage = { url: string; width: number; height: number; alt?: string };

const escA = (s: unknown) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
const escX = (s: unknown) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&apos;" })[c]!);
const strip = (s: unknown) => String(s ?? "").replace(/[\uE000-\uE003]/g, "").replace(/\{\{[^}]*\}\}/g, "").replace(/\s+/g, " ").trim();

// ---- addresses ----------------------------------------------------------------------------------------------------------------
/** "/Resources/Guides/" → "/resources/guides"; "" or "/" → "". At most 3 parts of a-z, 0-9 and dashes. */
export function normPrefix(p: unknown): string | null {
  const s = String(p ?? "").trim().toLowerCase().replace(/^https?:\/\/[^/]+/, "").replace(/[?#].*$/, "").replace(/\/+$/, "");
  if (!s || s === "/") return "";
  const parts = s.replace(/^\/+/, "").split("/");
  if (parts.length > 3 || parts.some((x) => !/^[a-z0-9][a-z0-9-]{0,40}$/.test(x))) return null;
  return `/${parts.join("/")}`;
}
/** "https://www.acme.com/resources/" → { host: "www.acme.com", prefix: "/resources" } (null when it isn't an address). */
export function parseSiteAddress(s: unknown): LpSite | null {
  const raw = String(s ?? "").trim().toLowerCase().replace(/^https?:\/\//, "");
  const i = raw.indexOf("/"); const host = (i < 0 ? raw : raw.slice(0, i)).replace(/:\d+$/, "").replace(/\.$/, "");
  if (!/^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(host)) return null;
  const prefix = normPrefix(i < 0 ? "" : raw.slice(i)); if (prefix === null) return null;
  return { host, prefix };
}
export const siteOrigin = (s: LpSite) => `https://${s.host}`;
export const pageUrl = (s: LpSite, slug: string) => `https://${s.host}${s.prefix}/${slug}`;
export const sitemapUrl = (s: LpSite) => `https://${s.host}${s.prefix}/sitemap.xml`;
/** The company's own site for Organization.url: the path site's host, or a subdomain's parent (go.acme.com → acme.com). */
export const orgUrl = (s: LpSite) => `https://${s.prefix ? s.host : s.host.split(".").length > 2 ? s.host.split(".").slice(1).join(".") : s.host}`;

/** Does this page show on Google? Only on the customer's own domain, only the page everyone gets (Base or an audience
 *  version, which canonicalise to the page's address), never company pages, tag-filled pages or previews. */
export function showsOnGoogle(o: { google?: boolean; onSite: boolean; personal: boolean; preview?: boolean }): boolean {
  return o.onSite && !o.personal && !o.preview && o.google !== false;
}

// ---- head tags --------------------------------------------------------------------------------------------------------------
export type SeoHead = {
  index: boolean; canonical?: string; title: string; description: string; siteName?: string;
  /** og:url (left out on personal pages so a shared company link keeps its own preview). */
  url?: string; image?: ShareImage | null; jsonLd?: object | null;
};
/** robots + canonical + Open Graph + Twitter card + JSON-LD, ready for <head>. */
export function seoHead(h: SeoHead): string {
  const t = strip(h.title), d = strip(h.description);
  const out: string[] = [];
  if (!h.index) out.push(`<meta name="robots" content="noindex,nofollow">`);
  if (h.canonical) out.push(`<link rel="canonical" href="${escA(h.canonical)}">`);
  out.push(`<meta property="og:type" content="website">`, `<meta property="og:title" content="${escA(t)}">`);
  if (d) out.push(`<meta property="og:description" content="${escA(d)}">`);
  if (h.url) out.push(`<meta property="og:url" content="${escA(h.url)}">`);
  if (h.siteName) out.push(`<meta property="og:site_name" content="${escA(strip(h.siteName))}">`);
  out.push(`<meta property="og:locale" content="en_US">`);
  if (h.image?.url) {
    out.push(`<meta property="og:image" content="${escA(h.image.url)}">`, `<meta property="og:image:width" content="${h.image.width}">`, `<meta property="og:image:height" content="${h.image.height}">`);
    if (h.image.alt || t) out.push(`<meta property="og:image:alt" content="${escA(strip(h.image.alt) || t)}">`);
  }
  out.push(`<meta name="twitter:card" content="${h.image?.url ? "summary_large_image" : "summary"}">`, `<meta name="twitter:title" content="${escA(t)}">`);
  if (d) out.push(`<meta name="twitter:description" content="${escA(d)}">`);
  if (h.image?.url) out.push(`<meta name="twitter:image" content="${escA(h.image.url)}">`);
  if (h.jsonLd) out.push(`<script type="application/ld+json">${ldJson(h.jsonLd)}</script>`);
  return out.join("");
}
/** JSON for a <script> block: "<", ">", "&" and line separators escaped so the text can't close the tag. */
export const ldJson = (o: object) => JSON.stringify(o).replace(/</g, "\\u003c").replace(/>/g, "\\u003e").replace(/&/g, "\\u0026").replace(/\u2028/g, "\\u2028").replace(/\u2029/g, "\\u2029");

// ---- structured data --------------------------------------------------------------------------------------------------------
/** A page's FAQ pairs (every visible FAQ section, "Question | answer" per line, words already filled). */
export function faqPairs(sections: Pick<Section, "kind" | "f" | "hidden">[]): { q: string; a: string }[] {
  return sections.filter((s) => s.kind === "faq" && !s.hidden).flatMap((s) => String(s.f.items ?? "").split("\n").map((l) => l.split("|").map((x) => strip(x))))
    .filter((c) => c[0] && c[1]).map((c) => ({ q: c[0]!, a: c.slice(1).join(" | ") })).slice(0, 30);
}
/** Organization + WebPage always; FAQPage when the page has questions; BreadcrumbList when it lives under a path. */
export function jsonLdFor(o: { url: string; title: string; description: string; brand: { name: string; logoUrl?: string }; site?: LpSite | null; image?: string; faq?: { q: string; a: string }[]; updatedAt?: string }): object {
  const org: Record<string, unknown> = { "@type": "Organization", "@id": `${o.site ? orgUrl(o.site) : o.url}#organization`, name: strip(o.brand.name) || (o.site ? orgUrl(o.site).replace(/^https:\/\//, "") : "") || new URL(o.url).hostname };
  if (o.site) org.url = orgUrl(o.site);
  if (/^https:\/\//.test(o.brand.logoUrl ?? "")) org.logo = o.brand.logoUrl;
  const page: Record<string, unknown> = { "@type": "WebPage", "@id": o.url, url: o.url, name: strip(o.title), inLanguage: "en-US", publisher: { "@id": org["@id"] } };
  if (strip(o.description)) page.description = strip(o.description);
  if (o.image) page.primaryImageOfPage = { "@type": "ImageObject", url: o.image };
  if (o.updatedAt && !Number.isNaN(Date.parse(o.updatedAt))) page.dateModified = new Date(o.updatedAt).toISOString();
  const graph: Record<string, unknown>[] = [org, page];
  if (o.faq?.length) graph.push({ "@type": "FAQPage", "@id": `${o.url}#faq`, url: o.url, mainEntity: o.faq.map((x) => ({ "@type": "Question", name: x.q, acceptedAnswer: { "@type": "Answer", text: x.a } })) });
  if (o.site?.prefix) {
    const crumb = { "@type": "BreadcrumbList", "@id": `${o.url}#breadcrumb`, itemListElement: [
      { "@type": "ListItem", position: 1, name: "Home", item: `${siteOrigin(o.site)}/` },
      { "@type": "ListItem", position: 2, name: strip(o.title), item: o.url }] };
    graph.push(crumb); page.breadcrumb = { "@id": crumb["@id"] };
  }
  return { "@context": "https://schema.org", "@graph": graph };
}

/** schema.org shape check (what Google's Rich Results test and the schema.org validator need from these types).
 *  Returns plain problems; empty = valid. */
export function checkJsonLd(doc: unknown): string[] {
  const bad: string[] = [];
  const o = doc as Record<string, any>;
  if (!o || typeof o !== "object") return ["not an object"];
  if (o["@context"] !== "https://schema.org") bad.push("@context must be https://schema.org");
  const nodes: Record<string, any>[] = Array.isArray(o["@graph"]) ? o["@graph"] : [o];
  const abs = (u: unknown) => typeof u === "string" && /^https:\/\/[^\s"<>]+$/.test(u);
  const txt = (u: unknown) => typeof u === "string" && u.trim().length > 0;
  const ids = new Set(nodes.map((n) => n?.["@id"]).filter(Boolean));
  for (const n of nodes) {
    const t = n?.["@type"];
    if (!txt(t)) { bad.push("a node has no @type"); continue; }
    if (n["@id"] !== undefined && !txt(n["@id"])) bad.push(`${t}: @id must be text`);
    switch (t) {
      case "Organization":
        if (!txt(n.name)) bad.push("Organization.name missing");
        if (n.url !== undefined && !abs(n.url)) bad.push("Organization.url must be an absolute https URL");
        if (n.logo !== undefined && !abs(n.logo)) bad.push("Organization.logo must be an absolute https URL");
        break;
      case "WebPage":
        if (!txt(n.name)) bad.push("WebPage.name missing");
        if (!abs(n.url)) bad.push("WebPage.url must be an absolute https URL");
        if (n.publisher && n.publisher["@id"] && !ids.has(n.publisher["@id"])) bad.push("WebPage.publisher points at nothing");
        if (n.breadcrumb && !ids.has(n.breadcrumb["@id"])) bad.push("WebPage.breadcrumb points at nothing");
        if (n.dateModified !== undefined && Number.isNaN(Date.parse(n.dateModified))) bad.push("WebPage.dateModified isn't a date");
        break;
      case "FAQPage":
        if (!Array.isArray(n.mainEntity) || !n.mainEntity.length) { bad.push("FAQPage.mainEntity must list questions"); break; }
        n.mainEntity.forEach((qn: any, i: number) => {
          if (qn?.["@type"] !== "Question") bad.push(`FAQPage question ${i + 1}: @type must be Question`);
          if (!txt(qn?.name)) bad.push(`FAQPage question ${i + 1}: name missing`);
          if (qn?.acceptedAnswer?.["@type"] !== "Answer" || !txt(qn?.acceptedAnswer?.text)) bad.push(`FAQPage question ${i + 1}: acceptedAnswer must be an Answer with text`);
        });
        break;
      case "BreadcrumbList": {
        const it = n.itemListElement;
        if (!Array.isArray(it) || it.length < 2) { bad.push("BreadcrumbList needs at least 2 items"); break; }
        it.forEach((x: any, i: number) => {
          if (x?.["@type"] !== "ListItem") bad.push(`Breadcrumb ${i + 1}: @type must be ListItem`);
          if (x?.position !== i + 1) bad.push(`Breadcrumb ${i + 1}: position must be ${i + 1}`);
          if (!txt(x?.name)) bad.push(`Breadcrumb ${i + 1}: name missing`);
          if (!abs(x?.item) && i < it.length - 1) bad.push(`Breadcrumb ${i + 1}: item must be an absolute https URL`);
        });
        break;
      }
      default: bad.push(`unexpected @type ${t}`);
    }
  }
  return bad;
}

// ---- sitemap / robots ---------------------------------------------------------------------------------------------------------
export type SitemapEntry = { url: string; lastmod?: string };
export function sitemapXml(entries: SitemapEntry[]): string {
  const day = (s?: string) => (s && !Number.isNaN(Date.parse(s)) ? new Date(s).toISOString().slice(0, 10) : "");
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${entries.map((e) => `  <url><loc>${escX(e.url)}</loc>${day(e.lastmod) ? `<lastmod>${day(e.lastmod)}</lastmod>` : ""}</url>`).join("\n")}${entries.length ? "\n" : ""}</urlset>\n`;
}
/** robots.txt for a subdomain we serve whole (a path site's robots.txt is the customer's own: they add the Sitemap line). */
export function robotsTxt(site: LpSite): string {
  return `User-agent: *\nAllow: /\nDisallow: ${site.prefix}/a/\n\nSitemap: ${sitemapUrl(site)}\n`;
}

// ---- your own domain at a path: the customer's reverse proxy -----------------------------------------------------------------
/** Where the customer's site sends <prefix>/* (our network; `target` is our CNAME / proxy host). */
export const proxyBase = (target: string, host: string) => `https://${target}/lp-site/${host}`;
export type ProxyHost = "cloudflare" | "vercel" | "netlify" | "nginx";
export const PROXY_HOSTS: { key: ProxyHost; label: string; file: string }[] = [
  { key: "vercel", label: "Vercel", file: "vercel.json" },
  { key: "netlify", label: "Netlify", file: "_redirects" },
  { key: "cloudflare", label: "Cloudflare", file: "Worker" },
  { key: "nginx", label: "Nginx", file: "server block" },
];
/** The exact snippet per host for "send <host><prefix>/… to our pages". */
export function proxySnippet(kind: ProxyHost, site: LpSite, target: string): string {
  const to = proxyBase(target, site.host), p = site.prefix;
  if (kind === "vercel") return JSON.stringify({ rewrites: [{ source: `${p}/:path*`, destination: `${to}/:path*` }] }, null, 2);
  if (kind === "netlify") return `${p}/*  ${to}/:splat  200!`;
  if (kind === "nginx") return `location ${p}/ {\n  proxy_pass ${to}/;\n  proxy_set_header Host ${target};\n  proxy_ssl_server_name on;\n  proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;\n}`;
  return `// Worker route: ${site.host}${p}/*\nexport default {\n  async fetch(req) {\n    const u = new URL(req.url);\n    const rest = u.pathname.slice(${JSON.stringify(p)}.length);\n    return fetch(${JSON.stringify(to)} + rest + u.search, req);\n  },\n};`;
}
