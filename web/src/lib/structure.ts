// Competitor site structure: the shapes the Site structure tab and Compare draw, shared by demo and live.
// What kind a section is (integrations, comparisons, templates…), the "You" numbers from your own site's structure,
// and Compare's rows. Pure: no data, no demo, safe in the browser and on the server.

export type Kind = "integrations" | "comparisons" | "templates" | "glossary" | "blog" | "customers" | "docs" | "tools" | "locations" | "product" | "lang" | "pricing" | "home" | "other";

/** Each kind: its name, the address slot for its pattern, what planning it is called, and whether it's editorial
 *  (one template, but nothing to copy as a template: blog posts, stories, help docs). */
export const KIND: Record<Kind, { name: string; slot: string; plan?: string; names?: boolean; editorial?: boolean }> = {
  integrations: { name: "Integrations", slot: "app", plan: "integration pages" },
  comparisons: { name: "Comparisons", slot: "competitor", plan: "comparison pages", names: true },
  templates: { name: "Templates", slot: "name", plan: "template pages" },
  glossary: { name: "Glossary", slot: "term", plan: "glossary pages" },
  blog: { name: "Blog", slot: "post", plan: "blog posts", editorial: true },
  customers: { name: "Customer stories", slot: "customer", editorial: true },
  docs: { name: "Help docs", slot: "article", editorial: true },
  tools: { name: "Free tools", slot: "tool", plan: "tool pages" },
  locations: { name: "Location pages", slot: "place", plan: "location pages" },
  product: { name: "Product pages", slot: "page", plan: "product pages" },
  lang: { name: "Translated pages", slot: "lang" },
  pricing: { name: "Pricing", slot: "page" },
  home: { name: "Home page", slot: "page" },
  other: { name: "Other", slot: "page" },
};

const LANGS = new Set("ar bg bn ca cs da de el en es et fa fi fr he hi hr hu id it ja ko lt lv ms nb nl no pl pt ro ru sk sl sr sv th tr uk vi zh".split(" "));
/** "/de/", "/pt-br/", "/en-gb/": a language folder. */
export const isLang = (seg: string) => { const m = seg.toLowerCase().match(/^([a-z]{2})(?:[-_][a-z]{2,4})?$/); return !!m && LANGS.has(m[1]!) && seg.toLowerCase() !== "en-us" ? true : false; };

/** A section's kind from its address ("/integrations/", "/vs/", "/pricing"). */
export function kindOf(path: string): Kind {
  if (path === "/" ) return "home";
  if (path === "Other") return "other";
  const seg = (path.split("/").filter(Boolean)[0] ?? "").toLowerCase();
  if (path === "/{lang}/" || isLang(seg)) return "lang";
  if (/^(integrations?|apps?|connectors?|marketplace|plugins?|extensions?|addons?|add-ons?)$/.test(seg)) return "integrations";
  if (/^(vs|versus|compare|comparisons?|alternatives?|competitors?|switch|switching)$/.test(seg) || /-vs-|-alternatives?$/.test(seg)) return "comparisons";
  if (/^(templates?|examples?|samples?|forms?|clauses?)$/.test(seg)) return "templates";
  if (/^(glossary|dictionary|terms|definitions?|wiki|encyclopedia|what-is)$/.test(seg)) return "glossary";
  if (/^(blog|news|articles?|insights|resources|guides?|posts?|learn|academy|library|magazine|hub|webinars?|podcasts?|events?|reports?|ebooks?)$/.test(seg)) return "blog";
  if (/^(customers?|case-stud(y|ies)|stories|success-stories|testimonials|reviews)$/.test(seg)) return "customers";
  if (/^(docs?|help|support|kb|knowledge-base|documentation|api|developers?|changelog|faq)$/.test(seg)) return "docs";
  if (/^(tools?|calculators?|generators?|free-tools?|graders?|checkers?)$/.test(seg)) return "tools";
  if (/^(locations?|cities|city|near-me|areas?|states?|countries)$/.test(seg)) return "locations";
  if (/^(features?|product|products|platform|solutions?|use-cases?|industries|industry|for|roles?|teams?)$/.test(seg)) return "product";
  if (/^(pricing|plans|price)$/.test(seg)) return "pricing";
  return "other";
}

// ---- the stored shape --------------------------------------------------------------------------------------------

/** A child row in the tree: a subfolder, a top page, or "… N more pages". */
export type SKid = { path: string; pages: number | null; traffic: number | null; kw: number | null; page?: boolean; more?: boolean; you?: number | null };
/** A top-level section. `traffic` null = no keyword rows land in it (shown "—", never 0). */
export type SFolder = { path: string; kind: Kind; pages: number | null; traffic: number | null; kw: number | null; pattern?: boolean; kids: SKid[]; you?: number };
export type SBlock = { tag: string; text: string; note: string };
/** One sample page, top to bottom. */
export type SOutline = { url: string; words: number; links: number; schema: string[]; linksTo: string; cta: string; blocks: SBlock[] };
export type SPattern = { shape: string; section: string; kind: Kind; pages: number; traffic: number | null; since: string | null; sample: string | null; outline: SOutline | null; keywords: string[]; you?: number };
export type STake = { text: string; section?: string; kind?: Kind; skip?: boolean; keywords?: string[] };
export type TakeStatus = "done" | "writing" | "waiting_ai" | "failed" | "none";
export type SiteStructure = {
  domain: string; mine: boolean; period: string; at: string;
  pages: number | null; traffic: number | null;
  folders: SFolder[]; patterns: SPattern[];
  files: { read: number; total: number; capped: boolean };
  takeaways: STake[] | null; takeawayStatus: TakeStatus;
  /** Pages per kind and per folder ("/blog/", "/blog/how-to/", "/pricing"), for the "You" numbers on other sites. */
  byKind: Partial<Record<Kind, number>>; byPath: Record<string, number>;
  /** Last address parts on the site (own site only), so a competitor's page can show whether you have one too. */
  slugs?: string[];
  you?: { pages: number | null; sections: number; patterns: number; traffic: number | null };
};

export const lastSlug = (path: string) => (path.replace(/\/+$/, "").split("/").pop() ?? "").toLowerCase();

/** A competitor's structure with your own numbers beside each section, pattern and total. */
export function withYou(theirs: SiteStructure, mine: SiteStructure | null): SiteStructure {
  if (!mine || theirs.mine) return theirs;
  const slugs = new Set(mine.slugs ?? []);
  const other = mine.folders.find((f) => f.path === "Other")?.pages ?? 0;
  const youOf = (f: { path: string; kind: Kind }) =>
    f.path === "Other" ? other : f.kind === "home" ? (mine.pages ? 1 : 0) : ["other", "pricing"].includes(f.kind) ? mine.byPath[f.path] ?? 0 : f.kind === "lang" ? mine.byKind.lang ?? 0 : mine.byKind[f.kind] ?? 0;
  return {
    ...theirs,
    folders: theirs.folders.map((f) => ({ ...f, you: youOf(f), kids: f.kids.map((k) => ({ ...k, you: k.more ? undefined : k.page ? (slugs.has(lastSlug(k.path)) ? 1 : null) : mine.byPath[k.path] ?? 0 })) })),
    patterns: theirs.patterns.map((p) => ({ ...p, you: p.kind === "other" ? mine.byPath[p.section] ?? 0 : mine.byKind[p.kind] ?? 0 })),
    you: { pages: mine.pages, sections: mine.folders.length, patterns: mine.patterns.length, traffic: mine.traffic },
  };
}

/** Share of a site's search traffic, 0–100. */
export const shareOf = (t: number | null, total: number | null) => (t === null || !total ? null : (t / total) * 100);
export const pct = (s: number | null) => (s === null ? "—" : s > 0 && s < 1 ? "<1%" : `${Math.round(s)}%`);
export const pctWords = (s: number | null) => (s === null ? "—" : s > 0 && s < 1 ? "under 1%" : `${Math.round(s)}%`);
/** "149K", "6.2K", "214". */
export const compact = (n: number | null) => (n === null ? "—" : n >= 1e6 ? `${(n / 1e6).toFixed(n >= 1e7 ? 0 : 1).replace(/\.0$/, "")}M` : n >= 1e4 ? `${Math.round(n / 1e3)}K` : n >= 1e3 ? `${(n / 1e3).toFixed(1).replace(/\.0$/, "")}K` : String(Math.round(n)));
export const num = (n: number | null | undefined) => (n === null || n === undefined ? "—" : Math.round(n).toLocaleString("en-US"));
/** "2024-03" → "Mar 2024". */
export const monthYear = (p: string | null) => { if (!p) return "—"; const d = new Date(`${p.slice(0, 7)}-15T00:00:00Z`); return Number.isNaN(d.getTime()) ? "—" : d.toLocaleDateString("en-US", { month: "short", year: "numeric", timeZone: "UTC" }); };
export const planLabel = (k?: Kind) => (k && KIND[k].plan ? `Plan ${KIND[k].plan}` : "");

// ---- Compare ---------------------------------------------------------------------------------------------------------

export type CompareCell = { pages: number; share: number | null } | null;
export type CompareRow = { kind: Kind; name: string; shape: string; cells: CompareCell[]; missing: boolean; plan: string; keywords: string[] };

/** Sections down the side (by kind), you and each competitor across. "Missing" = you have none and 2+ competitors get
 *  real traffic (2%+) from it; a Plan button also shows when 2+ competitors get 10%+ and you have under a tenth of
 *  their usual page count. */
export function compareRows(mine: SiteStructure | null, sites: SiteStructure[]): CompareRow[] {
  const all = [mine, ...sites];
  const kinds = new Set<Kind>();
  for (const s of all) for (const f of s?.folders ?? []) if (!["home", "other", "pricing"].includes(f.kind)) kinds.add(f.kind);
  const cellOf = (s: SiteStructure | null, k: Kind): CompareCell => {
    const fs = (s?.folders ?? []).filter((f) => f.kind === k);
    const pages = fs.reduce((n, f) => n + (f.pages ?? 0), 0);
    if (!pages) return null;
    const t = fs.some((f) => f.traffic !== null) ? fs.reduce((n, f) => n + (f.traffic ?? 0), 0) : null;
    return { pages, share: shareOf(t, s?.traffic ?? null) };
  };
  const rows = [...kinds].map((k) => {
    const cells = all.map((s) => cellOf(s, k));
    const them = cells.slice(1);
    const real = them.filter((c) => (c?.share ?? 0) >= 2).length;
    const big = them.filter((c) => (c?.share ?? 0) >= 10);
    const pagesSorted = them.filter((c): c is NonNullable<CompareCell> => !!c).map((c) => c.pages).sort((a, b) => a - b);
    const median = pagesSorted.length ? pagesSorted[Math.floor(pagesSorted.length / 2)]! : 0;
    const missing = !cells[0] && real >= 2;
    const behind = !KIND[k].editorial && !!cells[0] && big.length >= 2 && cells[0].pages < median / 10;
    // The shape: the pattern of the competitor with the most pages in it, else its folder.
    const owner = sites.filter((s) => s.folders.some((f) => f.kind === k)).sort((a, b) => (cellOf(b, k)?.pages ?? 0) - (cellOf(a, k)?.pages ?? 0))[0];
    const pat = owner?.patterns.find((p) => p.kind === k);
    const shape = pat?.shape ?? owner?.folders.find((f) => f.kind === k)?.path ?? mine?.patterns.find((p) => p.kind === k)?.shape ?? mine?.folders.find((f) => f.kind === k)?.path ?? "";
    const keywords = [...new Set(sites.flatMap((s) => s.patterns.filter((p) => p.kind === k).flatMap((p) => p.keywords)))].slice(0, 5);
    return { kind: k, name: KIND[k].name, shape, cells, missing, plan: (missing || behind) && KIND[k].plan ? planLabel(k) : "", keywords, sum: them.reduce((n, c) => n + (c?.share ?? 0), 0) };
  });
  return rows.sort((a, b) => b.sum - a.sum).map(({ sum: _s, ...r }) => r);
}
