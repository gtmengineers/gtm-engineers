// Landing page renderer (lib/lp-render.ts): the page (fragment + CSS + fonts), the full HTML document, and a resolved page
// as a document (hosted pages, previews).
import type { PartRule, Section } from "../lp";
import { fillTags, stripHL } from "../abm-lp-tags";
import type { Resolved } from "../lp-versions";
import { layoutOf } from "../lp-layouts";
import { beaconScript } from "../lp-beacon";
import { faqPairs, jsonLdFor, seoHead, showsOnGoogle, type LpSite, type ShareImage } from "../lp-seo";
import { bgOf, lookOf, mockKind, serifOf } from "../lp-looks";
import { brandColors, themeOf } from "../lp-themes";
import { accentOf, brandAccent, contrast, esc, hex, httpsUrl, initials } from "./helpers";
import { lpCss, fontHrefOf } from "./css";
import { block, nav } from "./sections";
import { formSec } from "./form";
import type { Brand, Ctx, DocOpts, RenderOpts } from "./types";

export function renderLp(sections: Section[], brand0: Brand, o: RenderOpts = {}): { html: string; css: string; fontHref: string } {
  // A design's own palette and type (hero `theme`, lib/lp-themes.ts); `colors: brand` keeps the brand's color.
  // A version's accent still wins. No theme: the plain look.
  const heroT = sections.find((x) => x.kind === "hero" && (!x.hidden || o.showHidden)); const th = themeOf(heroT?.f.theme); const own = !!th && !brandColors(heroT?.f.colors);
  const brand: Brand = th ? { ...brand0, fonts: { head: th.head, body: th.body } } : brand0;
  const accent = own && !o.version?.accent ? hex(th!.accent, brandAccent(brand0)) : accentOf(brand0, o.version);
  const c: Ctx = { o, brand, accent, sections: sections.filter((s) => !s.hidden || o.showHidden) };
  // Landmarks for a website-grade page: the top bar is the <header>, the sections are <main>, the footer is <footer>.
  const out: string[] = [], head: string[] = [], foot: string[] = [];
  if (c.sections[0]?.kind !== "nav") head.push(nav({ id: "_nav", kind: "nav", f: {} }, c, true));
  for (let i = 0; i < c.sections.length; i++) {
    const s = c.sections[i]!, nx = c.sections[i + 1];
    // What the offer covers sits beside its form (the demo and report pattern).
    if (s.kind === "takeaways" && nx?.kind === "form") { out.push(formSec(nx, c, s)); i++; continue; }
    (s.kind === "nav" && i === 0 ? head : s.kind === "footer" ? foot : out).push(block(s, c));
  }
  if (!c.sections.some((s) => s.kind === "cta" || s.kind === "footer")) foot.push(`<footer class="pfoot"><div class="in">© ${new Date().getFullYear()} ${esc(brand.name)}</div></footer>`);
  const vc = o.version?.color ?? (o.account ? "#7c3aed" : "#8a8a99");
  const hero0 = c.sections.find((x) => x.kind === "hero"); const look = lookOf(hero0?.f.look);
  const polish = [...(look ? [`look:${look}`] : []), ...c.sections.map((x) => bgOf(x.f.bg)).filter(Boolean).map((b) => `bg:${b}`),
    ...c.sections.filter((x) => x.kind === "hero" && mockKind(x.f.mock) && mockKind(x.f.mock) !== "dashboard").map((x) => `mock:${mockKind(x.f.mock)}`)];
  if (th) polish.push(`theme:${th.key}${own ? "" : ":brand"}`);
  // The fallback logo mark takes the theme's accent when white reads on it, else its dark band (a real logo always wins).
  const bm = own ? (contrast("#ffffff", accent) >= 3 ? accent : th!.band) : "";
  // Dark palettes and dark solid tops: the logo for dark backgrounds (LOGO_CSS).
  const hc = th?.hero === "solid" ? (own ? th.heroColor! : accent) : ""; const dk = th?.mode === "dark" ? " lpdk" : hc && contrast("#ffffff", hc) > contrast("#12121a", hc) ? " lpdkt" : "";
  const html = `<div class="lpw"><div class="lp${look ? ` k-${look}` : ""}${th ? ` t-${th.key}` : ""}${dk}${o.showChanges ? " showchg" : ""}" data-v="${esc(o.version?.id ?? "base")}" style="--vc:${hex(vc, "#7c3aed")}${bm ? `;--bm:${bm}` : ""}">${head.join("")}<main>${out.join("")}</main>${foot.join("")}</div></div>`;
  return { html, css: lpCss(brand, accent, [...c.sections.map((s) => `${s.kind}:${layoutOf(s)}`), ...polish]), fontHref: fontHrefOf(brand, serifOf(look), !!th?.italic) };
}

/** A few seconds in, if the tab is still open: ask who the visitor's company is; on a match, fetch this page with that
 *  account's link and swap the page body in place (a short fade), keeping the address bar in step. No cookies. */
export function recognizeScript(r: { url: string; after: number }): string {
  const ms = Math.min(30, Math.max(2, Math.round(r.after))) * 1000;
  return `<script>(function(){var U=${JSON.stringify(r.url)};setTimeout(function(){if(document.hidden||/[?&]a=/.test(location.search))return;fetch(U,{credentials:"omit"}).then(function(x){return x.ok?x.json():null}).then(function(j){if(!j||!j.a)return;var q=new URLSearchParams(location.search);q.set("a",j.a);var h=location.pathname+"?"+q.toString()+location.hash;return fetch(h,{credentials:"same-origin"}).then(function(x){return x.ok?x.text():""}).then(function(t){var n=new DOMParser().parseFromString(t,"text/html").querySelector(".lpw"),c=document.querySelector(".lpw");if(!n||!c)return;c.style.transition="opacity .25s";c.style.opacity="0";setTimeout(function(){n.style.opacity="0";n.style.transition="opacity .25s";c.replaceWith(n);requestAnimationFrame(function(){n.style.opacity="1"});try{history.replaceState(null,"",h)}catch(e){}},260)})}).catch(function(){})},${ms})})();</script>`;
}

export function renderDocument(sections: Section[], brand: Brand, o: DocOpts): string {
  const r = renderLp(sections, brand, o);
  const b = o.beacon;
  const beacon = (b ? beaconScript(b) : "") + (o.recognize ? recognizeScript(o.recognize) : "");   // view on load + one section-depth event on hide (lib/lp-beacon.ts)
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${esc(stripHL(o.title))}</title><meta name="description" content="${esc(stripHL(o.description ?? ""))}">
${o.head ?? `${o.noindex ? `<meta name="robots" content="noindex,nofollow">` : ""}${o.canonical ? `<link rel="canonical" href="${esc(o.canonical)}">` : ""}`}<meta name="referrer" content="strict-origin-when-cross-origin">
<link rel="icon" href="${esc(httpsUrl(brand.logoUrl) || `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="8" fill="${brandAccent(brand)}"/><text x="16" y="22" font-family="Arial" font-size="18" font-weight="700" fill="#fff" text-anchor="middle">${initials(brand.name || "•").slice(0, 1)}</text></svg>`)}`)}">
<link rel="preconnect" href="https://fonts.googleapis.com"><link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link rel="preload" as="style" href="${esc(r.fontHref)}"><link rel="stylesheet" href="${esc(r.fontHref)}" media="print" onload="this.media='all'"><noscript><link rel="stylesheet" href="${esc(r.fontHref)}"></noscript>
<style>*{box-sizing:border-box}body{margin:0;background:#fff}.pvbar{position:sticky;top:0;background:#111827;color:#fff;font:13px system-ui;padding:8px 16px;z-index:99}
${r.css}</style></head><body>${o.previewBar ? `<div class="pvbar">${esc(o.previewBar)}</div>` : ""}
${r.html}
${o.tagSrc ? `<script async src="${esc(o.tagSrc)}"></script>` : ""}${beacon}
</body></html>`;
}

// ---- a resolved page as a document (hosted pages, previews) ----------------------------------------------------------------
type PageForDoc = { id: string; sections: Section[]; parts: Record<string, PartRule>; seo: { title: string; description: string; google?: boolean } };
/** Where a served page lives (lib/lp-seo.ts): its address (canonical), the customer's site when it's on their domain
 *  (null = our address: never on Google), the link-preview picture, the last edit (JSON-LD dateModified). */
export type PageWeb = { url: string; site: LpSite | null; image?: ShareImage | null; updatedAt?: string };
/** The full HTML for what resolve() picked: version accent and edition, the company's co-brand, tags filled. Company
 *  pages, tag-filled pages and previews are noindex. */
export function pageDocument(page: PageForDoc, r: Resolved, brand: Brand, o: { form: RenderOpts["form"]; tagSrc?: string; previewBar?: string; beacon?: DocOpts["beacon"]; highlight?: boolean; ai?: string[]; canonical?: string; web?: PageWeb; recognize?: DocOpts["recognize"] }): string {
  const hero = r.sections.find((s) => s.kind === "hero");
  const personal = r.kind === "company" || !!r.tags;
  const fillT = (t: string) => fillTags(t, r.tags).text;
  const title = personal && hero ? [hero.f.headline, hero.f.accent].filter(Boolean).map((x) => fillT(x!)).join(" ").trim() || fillT(page.seo.title) : fillT(page.seo.title);
  const acc = r.kind === "company" && r.account ? { name: r.account.name, domain: r.account.domain, logo: r.account.tags?.["company.logo"] } : null;
  const description = fillT(page.seo.description);
  // Website-ready head: only when the caller says where the page lives (served pages and edge files).
  const w = o.web;
  const head = w ? seoHead({
    index: showsOnGoogle({ google: page.seo.google, onSite: !!w.site, personal, preview: !!o.previewBar }),
    canonical: w.url, title, description, siteName: brand.name, url: personal ? undefined : w.url, image: w.image,
    jsonLd: o.previewBar ? null : jsonLdFor({ url: w.url, title, description, brand, site: w.site, image: w.image?.url, updatedAt: w.updatedAt,
      faq: faqPairs(r.sections.map((s) => (s.kind === "faq" ? { ...s, f: { ...s.f, items: fillT(String(s.f.items ?? "")) } } : s))) }),
  }) : undefined;
  return renderDocument(r.sections, brand, {
    title, description, noindex: personal || !!o.previewBar, tagSrc: o.tagSrc, previewBar: o.previewBar, beacon: o.beacon, canonical: o.canonical, head,
    recognize: r.kind === "company" || o.previewBar ? undefined : o.recognize,
    tags: r.tags, tagMode: o.highlight ? "highlight" : "fill", ai: o.ai, parts: page.parts, version: r.version, account: acc, form: o.form,
  });
}
