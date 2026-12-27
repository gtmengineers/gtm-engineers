// The proof library: case studies, customer logos, quotes, stats and assets (ebooks, reports), each tagged by industry,
// persona, company size and stage, with a source link. Only approved items with a source are ever used on a page.
// Pure: the editor (browser), the Make-version job and the hosted-page server all pick the same way.
//
// ## Picking (proof blocks select from the library; they don't hold their own copy)
//   A version's section override names items: overrides[sid].proof = [ids]. pickFor() keeps the named items that are
//   usable (approved + source + the right kind); when none are left it falls back to the nearest industry (same
//   industry, then the same family: Automotive ≈ Manufacturing, Credit unions ≈ Banking…), then any approved item.
//   Never an unapproved one. proofFields() turns the picks into the section's fields; the version's own field
//   overrides still win (a person's edit).
// ## Numbers
//   numbersIn() / unsourced(): every number in written copy must appear in a source (proof, brand facts, the base
//   page).
import type { Audience, Cond } from "./lp-versions";

export type ProofKind = "case" | "logo" | "quote" | "stat" | "asset";
export const PROOF_KINDS: ProofKind[] = ["case", "logo", "quote", "stat", "asset"];
export const PROOF_KIND_LABEL: Record<ProofKind, string> = { case: "Case study", logo: "Customer logo", quote: "Quote", stat: "Stat", asset: "Ebook or report" };
export type ProofStat = { value: string; label: string };
export type ProofTags = { industries: string[]; personas: string[]; sizes: string[]; stages: string[] };
export type ProofItem = {
  id: string; kind: ProofKind;
  /** The customer it's about (case, logo, quote, stat); empty for an asset. */
  customer: string; domain?: string;
  /** Case: the headline. Logo: the name shown. Quote/stat: a short label. Asset: its title. */
  title: string;
  stats: ProofStat[]; story?: string; quote?: string; person?: string; role?: string;
  /** https links to a logo and a photo. */
  logo?: string; photo?: string;
  /** Asset: the ebook document it opens (lib/lp-ebook.ts). */
  assetId?: string;
  tags: ProofTags;
  /** Where it's from (needed to approve). */
  source?: string;
  approved: boolean;
  from: "manual" | "site" | "link" | "brain" | "sample";
  createdAt: string; updatedAt: string;
};
/** Size buckets (employees). */
export const SIZES = [{ key: "1-50", label: "1–50", min: 1, max: 50 }, { key: "51-200", label: "51–200", min: 51, max: 200 }, { key: "201-1000", label: "201–1,000", min: 201, max: 1000 },
  { key: "1001-5000", label: "1,001–5,000", min: 1001, max: 5000 }, { key: "5000+", label: "5,000+", min: 5001, max: Infinity }] as const;
export const STAGES = [{ key: "target", label: "Target" }, { key: "aware", label: "Aware" }, { key: "interested", label: "Interested" }, { key: "sales", label: "With sales" }, { key: "opportunity", label: "Opportunity" }, { key: "won", label: "Customer" }] as const;

const norm = (s: unknown) => String(s ?? "").trim().toLowerCase();
const uniq = <T,>(a: T[]) => [...new Set(a)];

// ---- approval -------------------------------------------------------------------------------------------------------------
export const httpsOk = (s: unknown) => /^https?:\/\/[^\s"'<>]+\.[^\s"'<>]+$/i.test(String(s ?? "").trim());
/** Why it can't be approved (or null). */
export function approvalProblem(p: Pick<ProofItem, "kind" | "source" | "title" | "customer" | "stats" | "quote" | "story" | "assetId">): string | null {
  if (!httpsOk(p.source)) return "Add the source link to approve";
  if (p.kind === "case" && !p.title.trim()) return "Add the headline";
  if (p.kind === "quote" && !p.quote?.trim()) return "Add the quote";
  if (p.kind === "stat" && !p.stats.length) return "Add the number";
  if (p.kind === "logo" && !(p.customer.trim() || p.title.trim())) return "Add the company name";
  if (p.kind === "asset" && !p.title.trim()) return "Add the title";
  return null;
}
/** Approved, with a source: the only items pages may use. */
export const usable = (p: ProofItem) => p.approved && httpsOk(p.source);

// ---- what an audience is about --------------------------------------------------------------------------------------------
export type Target = { industries: string[]; titles: string[]; stages: string[]; sizeMin?: number; sizeMax?: number };
const isAud = (r: Cond | Audience): r is Audience => Array.isArray((r as Audience).rules);
/** The industries, titles, stages and size range an audience's rules name (all branches). */
export function targetOf(a: Audience | null | undefined, extra?: Partial<Target>): Target {
  const t: Target = { industries: [], titles: [], stages: [] };
  const walk = (x: Audience) => { for (const r of x.rules ?? []) {
    if (isAud(r)) { walk(r); continue; }
    if (r.field === "industry") t.industries.push(...(r.values ?? []));
    else if (r.field === "title") t.titles.push(...(r.values ?? []));
    else if (r.field === "stage") t.stages.push(...(r.values ?? []));
    else if (r.field === "size") { if (r.min != null) t.sizeMin = r.min; if (r.max != null) t.sizeMax = r.max; }
  } };
  if (a) walk(a);
  return { industries: uniq([...t.industries, ...(extra?.industries ?? [])].map((x) => x.trim()).filter(Boolean)), titles: uniq([...t.titles, ...(extra?.titles ?? [])]), stages: uniq([...t.stages, ...(extra?.stages ?? [])]),
    sizeMin: extra?.sizeMin ?? t.sizeMin, sizeMax: extra?.sizeMax ?? t.sizeMax };
}

/** Industry families: "nearest industry" when there's no exact match. */
const FAMILIES: string[][] = [
  ["manufacturing", "automotive", "auto components", "industrial", "engineering", "machinery", "chemicals", "steel", "metals", "electronics", "aerospace"],
  ["banking", "bank", "credit union", "financial services", "finance", "nbfc", "fintech", "insurance", "payments", "lending", "wealth"],
  ["software", "saas", "technology", "it services", "internet", "developer tools", "cloud"],
  ["healthcare", "health", "hospital", "pharma", "pharmaceuticals", "life sciences", "medical"],
  ["retail", "ecommerce", "e-commerce", "consumer", "d2c", "fmcg", "quick commerce"],
  ["logistics", "transport", "freight", "shipping", "supply chain"],
  ["legal services", "legal", "law firm"],
  ["agencies", "agency", "marketing", "advertising", "media"],
];
const familyOf = (s: string) => { const n = norm(s); return FAMILIES.findIndex((f) => f.some((w) => n === w || n.includes(w) || (w.length > 4 && w.includes(n) && n.length > 3))); };
/** 3 = same industry, 2 = same family, 0 = no tie. */
export function industryScore(itemInds: string[], want: string[]): number {
  let best = 0;
  for (const a of itemInds) for (const b of want) {
    const x = norm(a), y = norm(b); if (!x || !y) continue;
    if (x === y || x.includes(y) || y.includes(x)) return 3;
    const fa = familyOf(x), fb = familyOf(y); if (fa >= 0 && fa === fb) best = Math.max(best, 2);
  }
  return best;
}
function score(p: ProofItem, t: Target): number {
  const ind = industryScore(p.tags.industries, t.industries) * 10;
  const per = t.titles.length && p.tags.personas.some((x) => t.titles.some((y) => norm(y).includes(norm(x)) || norm(x).includes(norm(y)))) ? 2 : 0;
  const st = t.stages.length && p.tags.stages.some((x) => t.stages.map(norm).includes(norm(x))) ? 1 : 0;
  const sz = (t.sizeMin != null || t.sizeMax != null) && p.tags.sizes.some((k) => { const b = SIZES.find((s) => s.key === k); return b && b.max >= (t.sizeMin ?? 0) && b.min <= (t.sizeMax ?? Infinity); }) ? 1 : 0;
  return ind + per + st + sz;
}

/** Which kinds of items a section takes. */
export const KINDS_FOR: Record<string, ProofKind[]> = { case: ["case"], logos: ["logo", "case"], quote: ["quote", "case"], numbers: ["stat", "case"], asset: ["asset"] };
/** A case study stands in for a quote only when it has one, and for a stat only when it has numbers. */
const fits = (p: ProofItem, kinds: ProofKind[]) => kinds.includes(p.kind) && (p.kind !== "case" || (kinds[0] === "quote" ? !!p.quote : kinds[0] === "stat" ? p.stats.length > 0 : true));
/** Usable items of these kinds, best for the target first (ties: library order). Each with plain words for why. */
export function rankProof(items: ProofItem[], kinds: ProofKind[], t: Target): { item: ProofItem; why: string; score: number }[] {
  const ind = t.industries[0];
  return items.filter((p) => usable(p) && fits(p, kinds)).map((item, i) => {
    const s = score(item, t); const k = industryScore(item.tags.industries, t.industries);
    const why = k === 3 ? `Same industry (${item.tags.industries.find((x) => t.industries.some((y) => norm(x).includes(norm(y)) || norm(y).includes(norm(x)))) ?? ind})` : k === 2 ? `Closest industry to ${ind}` : ind ? `No ${ind} proof yet · closest approved` : "Approved";
    return { item, why, score: s * 1000 - i };
  }).sort((a, b) => b.score - a.score);
}
export type ProofPick = { items: ProofItem[]; why: string; fallback: boolean; dropped: string[] };
/** The items a section shows: the named ones that are usable, else the nearest industry, then any approved item. */
export function pickFor(sectionKind: string, ids: string[] | undefined, lib: Record<string, ProofItem> | ProofItem[], t: Target, n?: number): ProofPick {
  const all = Array.isArray(lib) ? lib : Object.values(lib);
  const kinds = KINDS_FOR[sectionKind] ?? [];
  const want = n ?? (sectionKind === "logos" ? 6 : sectionKind === "numbers" ? 4 : 1);
  const byId = new Map(all.map((p) => [p.id, p]));
  const dropped: string[] = [];
  const named = (ids ?? []).map((id) => byId.get(id)).filter((p): p is ProofItem => { if (!p) return false; if (!usable(p) || !fits(p, kinds)) { dropped.push(p.id); return false; } return true; });
  for (const id of ids ?? []) if (!byId.has(id)) dropped.push(id);
  if (named.length) return { items: named.slice(0, Math.max(want, named.length)), why: "Picked", fallback: false, dropped };
  const ranked = rankProof(all, kinds, t);
  if (sectionKind === "logos") {
    // A logo strip: same-industry logos first, then case-study customers, never duplicates.
    const seen = new Set<string>(); const out: ProofItem[] = [];
    // Logo items before case-study customers at the same fit.
    const order = [...ranked].sort((a, b) => Math.floor(b.score / 1000) - Math.floor(a.score / 1000) || Number(b.item.kind === "logo") - Number(a.item.kind === "logo"));
    for (const r of order) { const k = norm(r.item.customer || r.item.title); if (k && !seen.has(k)) { seen.add(k); out.push(r.item); } if (out.length >= want) break; }
    return { items: out, why: ranked[0]?.why ?? "Nothing approved yet", fallback: true, dropped };
  }
  return { items: ranked.slice(0, want).map((r) => r.item), why: ranked[0]?.why ?? "Nothing approved yet", fallback: true, dropped };
}

// ---- items → a section's fields ------------------------------------------------------------------------------------------
const whoOf = (p: ProofItem) => [p.person, [p.role, p.customer].filter(Boolean).join(", ")].filter(Boolean).join(" · ");
const statLines = (s: ProofStat[]) => s.filter((x) => x.value.trim()).slice(0, 4).map((x) => `${x.value.trim()} | ${x.label.trim()}`).join("\n");
const isFavicon = (u?: string) => !u || /google\.com\/s2\/favicons/.test(u);
/** The fields a section gets from its picked items (the version's own field overrides are laid over these). */
export function proofFields(sectionKind: string, items: ProofItem[]): Record<string, string> {
  const p = items[0]; if (!p) return {};
  switch (sectionKind) {
    case "case": return { title: p.title, body: p.story ?? "", quote: p.quote ?? "", who: p.quote ? whoOf(p) : "", stats: statLines(p.stats), metric: "" };
    case "logos": return { names: items.map((x) => (!isFavicon(x.logo) && httpsOk(x.logo) ? x.logo! : x.customer || x.title)).filter(Boolean).join("\n") };
    case "quote": return { quote: p.quote ?? "", who: whoOf(p) };
    case "numbers": return { items: statLines(items.flatMap((x) => (x.kind === "stat" ? x.stats.slice(0, 1) : x.stats.slice(0, 1)))) };
    case "asset": return p.assetId ? { asset: p.assetId } : {};
  }
  return {};
}
/** One section with its proof filled (used by applyOverrides when a library is given). */
export function fillProof(sectionKind: string, ids: string[] | undefined, lib: Record<string, ProofItem> | ProofItem[] | undefined, t: Target): { fields: Record<string, string>; pick: ProofPick } | null {
  if (!lib || !ids?.length || !KINDS_FOR[sectionKind]) return null;
  const pick = pickFor(sectionKind, ids, lib, t);
  return pick.items.length ? { fields: proofFields(sectionKind, pick.items), pick } : null;
}
/** Words that say what an item is ("Northline Motion story", "5 logos"). */
export const proofName = (p: ProofItem) => (p.kind === "case" ? `${p.customer || p.title} story` : p.kind === "logo" ? `${p.customer || p.title} logo` : p.kind === "quote" ? `${p.customer} quote` : p.kind === "stat" ? `${p.stats[0]?.value ?? ""} ${p.stats[0]?.label ?? ""}`.trim() : p.title);
/** Every piece of text an item vouches for (numbers are checked against this). */
export const proofText = (p: ProofItem) => [p.title, p.customer, p.story, p.quote, p.person, p.role, ...p.stats.flatMap((s) => [s.value, s.label])].filter(Boolean).join(" \n ");

// ---- numbers ------------------------------------------------------------------------------------------------------------
/** The numbers in some copy ("41%", "$1.2M", "3,200", "14"). Years like 2026 and single digits 1–9 alone are ignored. */
export function numbersIn(text: string): string[] {
  const out: string[] = [];
  for (const m of String(text ?? "").matchAll(/(?:[₹$€£]\s?)?\d[\d,]*(?:\.\d+)?\s?(?:%|x\b|k\b|m\b|cr\b|crore|lakh|l\b|bn\b)?/gi)) {
    const raw = m[0].trim(); const digits = raw.replace(/[^\d.]/g, "");
    if (!digits || /^[1-9]$/.test(digits) || /^(19|20)\d\d$/.test(digits)) continue;
    out.push(raw);
  }
  return uniq(out);
}
const canon = (s: string) => s.toLowerCase().replace(/[₹$€£\s,]/g, "").replace(/crore/g, "cr");
/** Numbers in `copy` that no source contains. */
export function unsourced(copy: string, sources: string[]): string[] {
  const hay = sources.map(canon).join(" | ");
  return numbersIn(copy).filter((n) => { const c = canon(n); const bare = c.replace(/(%|x|k|m|cr|lakh|l|bn)$/, ""); return !hay.includes(c) && !(bare.length > 1 && hay.includes(bare)); });
}

// ---- competitor names -----------------------------------------------------------------------------------------------------
/** The first competitor (by domain, e.g. ironclad.com → Ironclad) the copy names, or null. */
export function namesCompetitor(copy: string, competitors: string[]): string | null {
  for (const d of competitors) {
    const n = d.replace(/^https?:\/\//, "").replace(/^www\./, "").split(".")[0]!.replace(/[^a-z0-9]/gi, "");
    if (n.length > 2 && new RegExp(`\\b${n}\\b`, "i").test(copy)) return n.charAt(0).toUpperCase() + n.slice(1);
  }
  return null;
}

// ---- untrusted input → an item ---------------------------------------------------------------------------------------------
const clean = (s: unknown, n: number) => String(s ?? "").replace(/<[^>]*>/g, "").replace(/[ \t]+/g, " ").trim().slice(0, n);
const list = (v: unknown, n = 12, len = 60) => uniq((Array.isArray(v) ? v : String(v ?? "").split(/[,\n]/)).map((x) => clean(x, len)).filter(Boolean)).slice(0, n);
const url = (s: unknown) => { const v = clean(s, 500); return httpsOk(v) ? v : ""; };
/** An item from the person's input (create or update). Approval needs a source; changing an approved item's words keeps it
 *  approved only if the source is still there. */
export function cleanProof(b: any, cur?: ProofItem): Omit<ProofItem, "id" | "createdAt" | "updatedAt" | "from"> & { from?: ProofItem["from"] } {
  const kind: ProofKind = PROOF_KINDS.includes(b?.kind) ? b.kind : cur?.kind ?? "case";
  const pick = <K extends keyof ProofItem>(k: K, f: (v: unknown) => any) => (b && k in b ? f(b[k]) : cur?.[k]);
  const stats = b && "stats" in b ? (Array.isArray(b.stats) ? b.stats : []).slice(0, 6).map((s: any) => ({ value: clean(s?.value, 30), label: clean(s?.label, 80) })).filter((s: ProofStat) => s.value) : cur?.stats ?? [];
  const tags: ProofTags = {
    industries: b?.tags && "industries" in b.tags ? list(b.tags.industries) : cur?.tags.industries ?? [],
    personas: b?.tags && "personas" in b.tags ? list(b.tags.personas) : cur?.tags.personas ?? [],
    sizes: b?.tags && "sizes" in b.tags ? list(b.tags.sizes).filter((k) => SIZES.some((s) => s.key === k)) : cur?.tags.sizes ?? [],
    stages: b?.tags && "stages" in b.tags ? list(b.tags.stages).filter((k) => STAGES.some((s) => s.key === k)) : cur?.tags.stages ?? [],
  };
  const out = {
    kind, customer: pick("customer", (v) => clean(v, 80)) ?? "", domain: pick("domain", (v) => clean(v, 120).replace(/^https?:\/\//, "").replace(/\/.*$/, "")) || undefined,
    title: pick("title", (v) => clean(v, 160)) ?? "", stats, story: pick("story", (v) => clean(v, 2000)) || undefined, quote: pick("quote", (v) => clean(v, 600).replace(/^["“]|["”]$/g, "")) || undefined,
    person: pick("person", (v) => clean(v, 80)) || undefined, role: pick("role", (v) => clean(v, 80)) || undefined,
    logo: pick("logo", url) || undefined, photo: pick("photo", url) || undefined, assetId: pick("assetId", (v) => (/^[\w-]{2,40}$/.test(String(v ?? "")) ? String(v) : "")) || undefined,
    tags, source: pick("source", url) || undefined, approved: b && "approved" in b ? !!b.approved : cur?.approved ?? false,
  };
  if (out.approved && approvalProblem(out)) out.approved = false;
  return out;
}

// ---- reading a customer-story page (no AI: the person checks it and approves) ----------------------------------------------
/** A case study's parts from a page's HTML: title, story, the first quote, numbers with what they mean, the picture. */
export function caseFromHtml(html: string, pageUrl: string): Partial<ProofItem> {
  const meta = (p: string) => new RegExp(`<meta[^>]+(?:property|name)=["']${p}["'][^>]*content=["']([^"']+)["']`, "i").exec(html)?.[1] ?? new RegExp(`<meta[^>]+content=["']([^"']+)["'][^>]*(?:property|name)=["']${p}["']`, "i").exec(html)?.[1];
  const ent = (s: string) => s.replace(/&amp;/g, "&").replace(/&quot;/g, '"').replace(/&#39;|&rsquo;|&#8217;/g, "’").replace(/&lsquo;|&#8216;/g, "‘").replace(/&ldquo;|&#8220;/g, "“").replace(/&rdquo;|&#8221;/g, "”").replace(/&nbsp;/g, " ").replace(/&lt;/g, "<").replace(/&gt;/g, ">");
  const text = (s: string) => ent(s.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/gi, " ").replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ").trim();
  const body = html.replace(/<(nav|header|footer)[\s\S]*?<\/\1>/gi, " ");
  const h1 = text(/<h1[^>]*>([\s\S]*?)<\/h1>/i.exec(body)?.[1] ?? "");
  const title = clean(ent(meta("og:title") ?? "") || h1 || text(/<title>([\s\S]*?)<\/title>/i.exec(html)?.[1] ?? ""), 160);
  const paras = [...body.matchAll(/<p[^>]*>([\s\S]*?)<\/p>/gi)].map((m) => text(m[1]!)).filter((p) => p.length > 60);
  const bq = text(/<blockquote[^>]*>([\s\S]*?)<\/blockquote>/i.exec(body)?.[1] ?? "") || (/[“"]([^”"]{30,300})[”"]/.exec(text(body))?.[1] ?? "");
  const stats: ProofStat[] = [];
  for (const p of paras.concat(text(body).split(/(?<=[.!?])\s+/))) {
    for (const m of p.matchAll(/((?:[₹$€£]\s?)?\d[\d,.]*\s?(?:%|x|k|cr|crore|hours|hrs|days|weeks)?)\s+([a-z][^.,;:]{6,60})/gi)) {
      const v = m[1]!.trim(); if (/^(19|20)\d\d$/.test(v) || /^[1-9]$/.test(v) || stats.some((s) => s.value === v)) continue;
      stats.push({ value: v, label: m[2]!.trim() }); if (stats.length >= 4) break;
    }
    if (stats.length >= 4) break;
  }
  let host = ""; try { host = new URL(pageUrl).hostname.replace(/^www\./, ""); } catch { /* bad link */ }
  const og = ent(meta("og:image") ?? "");
  return { kind: "case", title, story: paras.slice(0, 2).join(" ").slice(0, 900) || undefined, quote: bq ? clean(bq, 600) : undefined, stats, photo: httpsOk(og) ? og : undefined, source: pageUrl, domain: host };
}
