// The one landing-page renderer: hosted pages (server), the editor canvas, thumbnails, compare and preview (browser)
// all call this, so the editor shows what a visitor gets. Pure string templates, no dependencies beyond lib/, safe in
// both runtimes.
//
// ## API
//   renderLp(sections, brand, opts) → { html, css, fontHref }: a fragment
//     (`<div class="lpw"><div class="lp">…</div></div>`) plus the CSS (once per document) and the Google Fonts URL.
//     Use in the editor/thumbnails.
//   renderDocument(sections, brand, opts & DocOpts) → string: a full HTML document (hosted pages, iframes).
//   lpCss(brand, accent): the CSS alone (scoped to .lp; inject once when rendering many fragments on one screen).
//   accentOf(brand, version?): the accent a page uses.
// Phone layout is container-based (@container on .lpw), not viewport media queries: put the fragment in a 390px box (or
// iframe) and it renders the phone layout. Every section carries data-sid, data-kind, data-name; changed sections also
// get class "chg" + data-changed="1" (styled when opts.showChanges, or by the editor). Text fields carry
// data-k="<sid>.<key>" when opts.editable. Tags: opts.tagMode "fill" (live; values or fallbacks), "chips" (editor:
// <span class="tok">), "highlight" (preview: <mark class="pz">).
//
// ## Files (lib/lp-render/)
//   types.ts (Brand, options, Ctx) · helpers.ts (escaping, links, colors) · text.ts (a field's words, tags, the
//   section wrapper) · marks.ts (logos and marks) · pictures.ts (illustrations, product shots, mocks, faces) · form.ts
//   (the form) · sections.ts (each kind's default drawing) · layouts.ts (non-default layouts, footer, pricing) · css.ts
//   (the page CSS, fonts) · layout-css.ts (layout CSS cut to what a page uses) · page.ts (renderLp, renderDocument,
//   pageDocument).
export { absolutePhotos } from "./lp-looks";
export type { Brand, DocOpts, RenderOpts, RenderVersion } from "./lp-render/types";
export { accentOf, brandAccent, contrast, esc, onColor, readableOnDark, readableOnWhite, tint } from "./lp-render/helpers";
export { fontHrefOf, lpCss } from "./lp-render/css";
export { pageDocument, renderDocument, renderLp, type PageWeb } from "./lp-render/page";
