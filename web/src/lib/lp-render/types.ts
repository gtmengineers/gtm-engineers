// Landing page renderer (lib/lp-render.ts): the brand, version and option shapes every part takes.
import type { PartRule, Section } from "../lp";
/** `logoDarkUrl`: the logo for dark backgrounds; without it the light logo is used everywhere. */
export type Brand = { name: string; logoUrl?: string; logoDarkUrl?: string; colors: string[]; fonts: { head: string; body: string } };
export type RenderVersion = { id: string; name: string; color: string; accent?: string; edition?: string };
export type RenderOpts = {
  /** Tag values for this visitor (null/undefined = everyone else: each tag's fallback). */
  tags?: Record<string, string> | null;
  tagMode?: "fill" | "chips" | "highlight";
  /** Parts, for a field's own fallback when a tag has no value. */
  parts?: Record<string, PartRule>;
  /** Highlight mode: part ids written by Claude when published (marked). */
  ai?: string[];
  version?: RenderVersion | null;
  /** The company a company page is for (co-brand pill, product-shot mark). */
  account?: { name: string; domain?: string; logo?: string } | null;
  changed?: string[]; showChanges?: boolean; showHidden?: boolean; editable?: boolean;
  form?: { action: string; hidden?: Record<string, string>; sent?: boolean; disabled?: boolean };
};
export type DocOpts = RenderOpts & {
  title: string; description?: string; noindex?: boolean; tagSrc?: string;
  /** A bar on top (signed-in preview). */
  previewBar?: string;
  /** Inline view beacon (live pages only): posts once per view to `url`. */
  beacon?: { url: string; pageId: string; versionId: string; holdout?: boolean; wouldBe?: string; account?: string };
  canonical?: string;
  /** Website-ready head tags (lib/lp-seo.ts seoHead: robots, canonical, link preview, JSON-LD). When set, it replaces the
   *  plain noindex / canonical tags above. */
  head?: string;
  /** Recognise the visitor's company `after` seconds in (live LinkedIn ad pages): asks `url`, and on a match
   *  swaps in that account's version without a reload. */
  recognize?: { url: string; after: number };
};

// The render context every section function takes.
export type Ctx = { o: RenderOpts; brand: Brand; accent: string; sections: Section[] };
