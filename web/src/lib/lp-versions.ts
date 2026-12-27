// Audience versions of a landing page and which one a visitor sees. Pure: no server or browser APIs, so the
// editor, preview, thumbnails and the hosted-page server all resolve the same way.
//
// ## The model
//   page.sections            the base page (everyone who matches nothing)
//   page.versions[]          audience versions, in priority order (first match wins):
//     { id, name, letter, color (PALETTE), accent?, edition?, audience, priority, overrides, status }
//     audience   = { match: "all" | "any", rules: (Cond | Audience)[] }  (AND / OR, nestable)
//     Cond       = { field: industry | size | title | list | tier | stage | utm_source | utm_campaign | country,
//                    values?: string[], min?, max? }   (size uses min/max; the rest values)
//     overrides  = { [section id]: { fields?: partial field values, hidden?, proof?: proof ids,
//                    image?: { url?, illo? } } }
//     status     = "draft" (preview only) | "ready" (served)
//   company pages            the per-account LpVersion rows (abm_lp_versions); they sit ON TOP of the audience
//                            version that account matches. Only their written parts ("Your Claude writes it") and
//                            parts a person edited are layered; tag fields are re-filled from the version's words.
//   page.holdout             % of anonymous visitors who match a version but see the base, to measure (default 20).
//
// ## Resolution: resolve(page, visitor, ctx)
//   1. company page (approved, or any written one in a preview) for the visitor's account → kind "company"
//   2. else the first "ready" version whose audience matches (account facts first, then what the visit says: utm,
//      title, country); a link can force one with visitor.version → kind "audience"
//   3. else the base → kind "base"
//   Holdout: an anonymous visitor (no account link) who matched a version is kept on the base when
//   hash(cookieId:pageId) % 100 < holdout. Sticky, no storage. Company links are never held out (a person sends
//   them).
//   Returns { versionId, kind, why (plain words), holdout, wouldBe, sections (effective), changed, tags, ... }.
import type { Stage } from "./abm-flow";
import type { LpAccount, LpPage, LpVersion, PartRule, Section } from "./lp";
import { fillTags, migrateText } from "./abm-lp-tags";
import { fillProof, targetOf, type ProofItem } from "./lp-proof";
import { BASE_EDITION, editionFor, type Ebook } from "./lp-ebook";

export const BASE_ID = "base";
/** Version colors, in the order new versions take them. Base is always the gray. */
export const PALETTE = [
  { name: "Gray", hex: "#8a8a99" }, { name: "Amber", hex: "#d97706" }, { name: "Teal", hex: "#0e7490" }, { name: "Violet", hex: "#7c3aed" },
  { name: "Pink", hex: "#db2777" }, { name: "Green", hex: "#15803d" }, { name: "Blue", hex: "#2563eb" }, { name: "Red", hex: "#dc2626" },
  { name: "Brown", hex: "#92400e" }, { name: "Indigo", hex: "#4f46e5" },
] as const;
export const BASE_COLOR = PALETTE[0].hex;
/** Company pages' color in switchers and chips. */
export const COMPANY_COLOR = "#7c3aed";
export const DEFAULT_HOLDOUT = 20;

export type CondField = "industry" | "size" | "title" | "list" | "tier" | "stage" | "utm_source" | "utm_campaign" | "country";
export type Cond = { field: CondField; values?: string[]; min?: number; max?: number };
export type Audience = { match: "all" | "any"; rules: (Cond | Audience)[] };
export type SectionOverride = { fields?: Record<string, string>; /** true: hidden in this version; false: shown here though Base hides it. */ hidden?: boolean; proof?: string[]; image?: { url?: string; illo?: string } };
export type PageVersion = {
  id: string; name: string; letter: string; color: string;
  /** The page's accent for this version (buttons, headline part, tints). Unset = the brand's. */
  accent?: string;
  /** Cover label of the ebook/asset ("Manufacturing edition") when the asset block doesn't set its own. */
  edition?: string;
  audience: Audience; priority: number; overrides: Record<string, SectionOverride>;
  status: "draft" | "ready"; createdAt: string; updatedAt: string; migratedFrom?: "rule" | "stage";
};
/** What we know about one request. Everything optional. */
export type Visitor = {
  accountId?: string; token?: string; industry?: string; size?: number; title?: string;
  utm?: { source?: string; campaign?: string }; country?: string;
  /** First-party cookie id (holdout bucket). */
  cookieId?: string;
  /** A link that names a version (?v=<id>), e.g. from an ad. Still subject to holdout. */
  version?: string;
};
/** An account's facts the audience rules read. */
export type AudienceAccount = { id: string; name: string; domain?: string; industry?: string; employees?: number; stage?: Stage | string; tier?: string; lists?: string[]; country?: string; tags?: Record<string, string> };
/** A landing-page account (lib/lp.ts LpAccount) as the audience rules read it. */
export const toAudienceAccount = (a: LpAccount): AudienceAccount => ({ id: a.id, name: a.name, domain: a.domain, industry: a.industry, employees: a.employees, stage: a.stage, country: a.tags?.["company.country"], tags: a.tags });
export type ResolveCtx = {
  accounts?: Record<string, AudienceAccount> | AudienceAccount[];
  /** Company pages by account id. */
  companyPages?: Record<string, LpVersion>;
  /** Token → account id (the hosted-page server passes the snapshot's map). */
  tokenToAccount?: (token: string) => string | null | undefined;
  /** Signed-in preview: drafts count, written-but-unapproved company pages show, no holdout. */
  preview?: boolean;
  /** Fill tags into the returned sections (default true). The renderer passes false and fills itself (chips or values). */
  fill?: boolean;
  /** Keep hidden sections (marked hidden: true) instead of dropping them (the editor grays them). */
  keepHidden?: boolean;
  /** The proof library (approved items; lib/lp-proof.ts): proof blocks fill from it (overrides[sid].proof), falling back to
   *  the nearest industry, then any approved item. Without it, sections keep their own words. */
  proof?: Record<string, ProofItem> | ProofItem[];
  /** Ebooks by id (lib/lp-ebook.ts): an asset section's cover shows the edition the version gets. */
  ebooks?: Record<string, Ebook>;
};
export type Resolved = {
  versionId: string; kind: "company" | "audience" | "base"; why: string;
  /** Held out: matched `wouldBe` but sees the base. */
  holdout: boolean; wouldBe?: string;
  accountId?: string; account?: AudienceAccount; version: PageVersion | null;
  /** The audience version under a company page (or the one shown). */
  audienceId: string;
  sections: Section[]; changed: string[]; hidden: string[];
  /** Tag values used (the account's on its approved company page or in a preview; else null = fallbacks). */
  tags: Record<string, string> | null;
};

// ---- small helpers ----------------------------------------------------------------------------------------------------------
const norm = (s: unknown) => String(s ?? "").trim().toLowerCase();
const pid = (sid: string, key: string) => `${sid}.${key}`;
/** FNV-1a 32-bit, as 0..99. Same in every runtime. */
export function bucket(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193); }
  return (h >>> 0) % 100;
}
export const inHoldout = (cookieId: string, pageId: string, pct: number) => pct > 0 && bucket(`${cookieId}:${pageId}`) < pct;
const titleCase = (s: string) => s.trim().replace(/\s+/g, " ").replace(/(^|\s)\S/g, (c) => c.toUpperCase());
const STAGE_WORD: Record<string, string> = { target: "Target", aware: "Aware", interested: "Interested", sales: "With sales", opportunity: "Opportunity", won: "Customer" };
const COUNTRY_ALIAS: Record<string, string> = { us: "united states", usa: "united states", uk: "united kingdom", gb: "united kingdom", in: "india", de: "germany", fr: "france", ca: "canada", au: "australia", sg: "singapore", nl: "netherlands", ie: "ireland" };
const country = (s: unknown) => { const n = norm(s); return COUNTRY_ALIAS[n] ?? n; };
const list = (v: string[] | undefined) => (v ?? []).map((x) => x.trim()).filter(Boolean);
const orWords = (v: string[]) => (v.length <= 2 ? v.join(" or ") : `${v.slice(0, -1).join(", ")} or ${v[v.length - 1]}`);
const num = (n: number) => n.toLocaleString("en-US");

/** A letter for a new version: the first letter of its name not yet used (B is the base). */
export function letterFor(name: string, taken: string[]): string {
  const used = new Set(["B", ...taken.map((x) => x.toUpperCase())]);
  for (const c of `${name.toUpperCase()}ACDEFGHIJKLMNOPQRSTUVWXYZ`) if (/[A-Z]/.test(c) && !used.has(c)) return c;
  return String(taken.length + 1);
}
/** The next palette color no version uses (wraps). */
export function colorFor(versions: Pick<PageVersion, "color">[]): string {
  const used = new Set(versions.map((v) => v.color.toLowerCase()));
  return (PALETTE.slice(1).find((p) => !used.has(p.hex)) ?? PALETTE[1 + (versions.length % (PALETTE.length - 1))]!).hex;
}
export const isAudience = (r: Cond | Audience): r is Audience => Array.isArray((r as Audience).rules);

// ---- matching -------------------------------------------------------------------------------------------------------------
type Facts = { industry?: string; size?: number; title?: string; lists?: string[]; tier?: string; stage?: string; utmSource?: string; utmCampaign?: string; country?: string };
function condHit(c: Cond, f: Facts): boolean {
  const vals = list(c.values).map(norm);
  switch (c.field) {
    case "industry": { const i = norm(f.industry); return !!i && vals.some((v) => !!v && (i.includes(v) || v.includes(i))); }
    case "size": { if (!f.size) return false; return (c.min == null || f.size >= c.min) && (c.max == null || f.size <= c.max) && (c.min != null || c.max != null); }
    case "title": { const t = norm(f.title); return !!t && vals.some((v) => !!v && t.includes(v)); }
    case "list": return (f.lists ?? []).some((l) => vals.includes(norm(l)));
    case "tier": return !!f.tier && vals.includes(norm(f.tier));
    case "stage": return !!f.stage && vals.includes(norm(f.stage));
    case "utm_source": return !!f.utmSource && vals.includes(norm(f.utmSource));
    case "utm_campaign": return !!f.utmCampaign && vals.includes(norm(f.utmCampaign));
    case "country": { const c0 = country(f.country); return !!c0 && vals.map(country).includes(c0); }
  }
}
/** A rule in plain words: "Industry is Manufacturing", "Company size 200–5,000". */
export function condWords(c: Cond): string {
  const v = list(c.values);
  switch (c.field) {
    case "industry": return `Industry is ${orWords(v)}`;
    case "size": return c.min != null && c.max != null ? `Company size ${num(c.min)}–${num(c.max)}` : c.min != null ? `Company size ${num(c.min)}+` : `Company size up to ${num(c.max ?? 0)}`;
    case "title": return `Job title contains ${orWords(v)}`;
    case "list": return v.length > 1 ? "On one of the chosen account lists" : "On the chosen account list";
    case "tier": return `Tier is ${orWords(v)}`;
    case "stage": return `Stage is ${orWords(v.map((x) => STAGE_WORD[x] ?? x))}`;
    case "utm_source": return `Ad source is ${orWords(v)}`;
    case "utm_campaign": return `Campaign is ${orWords(v)}`;
    case "country": return `Country is ${orWords(v)}`;
  }
}
export function audienceWords(a: Audience): string {
  const parts = a.rules.map((r) => (isAudience(r) ? `(${audienceWords(r)})` : condWords(r)));
  return parts.join(a.match === "all" ? " and " : " or ") || "Nobody yet";
}
/** What matched, in the visitor's own value where that reads better ("Industry is Manufacturing"). */
function hitWords(c: Cond, f: Facts): string {
  const v = list(c.values);
  const pick = (x: string | undefined) => v.find((y) => norm(x).includes(norm(y)) || norm(y).includes(norm(x))) ?? v[0]!;
  if (c.field === "industry" && f.industry) return `Industry is ${f.industry.trim()}`;
  if (c.field === "title") return `Job title contains ${pick(f.title)}`;
  if (c.field === "stage" || c.field === "tier" || c.field === "utm_source" || c.field === "utm_campaign" || c.field === "country") return condWords({ ...c, values: [v.find((y) => norm(y) === norm(({ stage: f.stage, tier: f.tier, utm_source: f.utmSource, utm_campaign: f.utmCampaign, country: f.country } as Record<string, string | undefined>)[c.field])) ?? (c.field === "country" ? f.country ?? v[0]! : v[0]!)] });
  return condWords(c);
}
/** Does the audience match? Returns the plain words of what matched, or null. Empty audiences never match. */
export function matchAudience(a: Audience, f: Facts): string | null {
  const rules = a.rules ?? [];
  if (!rules.length) return null;
  const hits = rules.map((r) => (isAudience(r) ? matchAudience(r, f) : condHit(r, f) ? hitWords(r, f) : null));
  if (a.match === "any") return hits.find((h) => h) ?? null;
  return hits.every((h) => h) ? hits.join(" and ") : null;
}

// ---- overrides --------------------------------------------------------------------------------------------------------------
/** Base sections with a version's overrides applied (fields merged, image, hidden). Never mutates its input. */
export function applyOverrides(sections: Section[], v: (Pick<PageVersion, "overrides"> & Partial<Pick<PageVersion, "id" | "audience" | "name">>) | null, keepHidden = false, lib?: Pick<ResolveCtx, "proof" | "ebooks">): { sections: Section[]; changed: string[]; hidden: string[] } {
  const changed: string[] = [], hidden: string[] = [], out: Section[] = [];
  const target = lib?.proof && v ? targetOf(v.audience, v.name ? { industries: [v.name] } : undefined) : null;
  for (const s0 of sections) {
    // An asset section shows the edition this version gets: explicit edition_id, else made for it, else its industry's.
    const eb = lib?.ebooks && s0.kind === "asset" && s0.f.asset ? lib.ebooks[s0.f.asset] : undefined;
    const ed = eb ? editionFor(eb, v?.id ? (v as PageVersion) : null, v?.overrides?.[s0.id]?.fields?.edition_id ?? s0.f.edition_id) : null;
    const s = eb ? { ...s0, f: { ...s0.f, edition_id: ed?.id ?? BASE_EDITION, ...(ed && !s0.f.edition ? { edition: ed.name } : {}) } } : s0;
    const o = v?.overrides?.[s.id];
    if (!o) { out.push(s); continue; }
    const f = { ...s.f };
    let diff = false;
    // Proof from the library first; the version's own field overrides (a person's edits) are laid over it.
    const pf = target ? fillProof(s.kind, o.proof, lib!.proof, target) : null;
    if (pf) for (const [k, val] of Object.entries(pf.fields)) if (!(o.fields && k in o.fields) && f[k] !== val) { f[k] = val; diff = true; }
    for (const [k, val] of Object.entries(o.fields ?? {})) if (typeof val === "string" && f[k] !== val) { f[k] = val; diff = true; }
    if (o.image?.url && f.image !== o.image.url) { f.image = o.image.url; diff = true; }
    if (o.image?.illo && f.illo !== o.image.illo) { f.illo = o.image.illo; diff = true; }
    if (o.proof?.length) diff = true;
    if (o.hidden) { hidden.push(s.id); if (keepHidden) out.push({ ...s, f, hidden: true }); continue; }
    // hidden: false shows a section that Base hides, in this version only.
    if (o.hidden === false && s.hidden) { const { hidden: _h, ...shown } = s; changed.push(s.id); out.push({ ...shown, f }); continue; }
    if (diff) changed.push(s.id);
    out.push(diff ? { ...s, f } : s);
  }
  return { sections: out, changed, hidden };
}
/** Deep-merge a PATCH of overrides: `null` removes a section's override or one field; empty overrides are dropped. */
export function mergeOverrides(cur: Record<string, SectionOverride>, patch: Record<string, Partial<SectionOverride> | null>): Record<string, SectionOverride> {
  const out: Record<string, SectionOverride> = structuredClone(cur ?? {});
  for (const [sid, p] of Object.entries(patch ?? {})) {
    if (p === null) { delete out[sid]; continue; }
    const o: SectionOverride = out[sid] ?? {};
    if (p.fields) { o.fields = { ...(o.fields ?? {}) }; for (const [k, v] of Object.entries(p.fields as Record<string, string | null>)) { if (v === null) delete o.fields[k]; else o.fields[k] = String(v); } if (!Object.keys(o.fields).length) delete o.fields; }
    // true hides in this version; false shows a section Base hides (the server sends false only then); null/absent removes.
    if ("hidden" in p) { if (p.hidden === true || p.hidden === false) o.hidden = p.hidden; else delete o.hidden; }
    if ("proof" in p) { if (p.proof?.length) o.proof = p.proof.slice(0, 20); else delete o.proof; }
    if ("image" in p) { if (p.image && (p.image.url || p.image.illo)) o.image = { ...(p.image.url ? { url: p.image.url } : {}), ...(p.image.illo ? { illo: p.image.illo } : {}) }; else delete o.image; }
    if (Object.keys(o).length) out[sid] = o; else delete out[sid];
  }
  return out;
}

// ---- migration: rule / stage parts → versions ----------------------------------------------------------------------------
/** Folds "Rule by industry" and "By funnel stage" parts into audience versions (one per industry / stage, ids stable
 *  so a page read twice gets the same ids), removes those parts, and marks the page model 2. Migrated versions are
 *  "ready". Industry versions come first, then stage, so a company matching both an industry and a stage rule gets
 *  only the industry version (the only lossy case). */
export function foldRules<T extends { sections: Section[]; parts: Record<string, PartRule>; versions?: PageVersion[]; updatedAt?: string; model?: number }>(page: T): T {
  const p = page;
  const versions: PageVersion[] = [...(p.versions ?? [])];
  const at = p.updatedAt ?? new Date(0).toISOString();
  const get = (kind: "rule" | "stage", value: string): PageVersion => {
    const id = `v_${kind === "rule" ? "ind" : "stg"}_${norm(value).replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 30) || "x"}`;
    let v = versions.find((x) => x.id === id);
    if (!v) {
      const name = kind === "rule" ? titleCase(value) : `Stage: ${STAGE_WORD[value] ?? value}`;
      v = { id, name, letter: letterFor(name, versions.map((x) => x.letter)), color: colorFor(versions), audience: { match: "all", rules: [{ field: kind === "rule" ? "industry" : "stage", values: [value] }] },
        priority: 0, overrides: {}, status: "ready", createdAt: at, updatedAt: at, migratedFrom: kind };
      versions.push(v);
    }
    return v;
  };
  const set = (v: PageVersion, id: string, text: string) => { const [sid, key] = id.split("."); if (!sid || !key || !p.sections.some((s) => s.id === sid)) return; const o = (v.overrides[sid] ??= {}); (o.fields ??= {})[key] = migrateText(text); };
  // Only parts of the page's own sections: marked parts of a page on the customer's site (website tag) keep their rules.
  const ruleParts = Object.entries(p.parts ?? {}).filter(([id, r]) => (r.how === "rule" || r.how === "stage") && p.sections.some((s) => s.id === id.split(".")[0]));
  for (const [id, r] of ruleParts.filter(([, r]) => r.how === "rule")) for (const x of r.rules ?? []) if (x.if?.trim() && x.then?.trim()) set(get("rule", x.if.trim()), id, x.then);
  for (const [id, r] of ruleParts.filter(([, r]) => r.how === "stage")) for (const [st, t] of Object.entries(r.byStage ?? {})) if (t?.trim()) set(get("stage", st), id, t);
  for (const [id] of ruleParts) delete p.parts[id];
  // Industry before stage, others keep their order.
  const rank = (v: PageVersion) => (v.migratedFrom === "stage" ? 1 : 0);
  const ordered = ruleParts.length ? [...versions].sort((a, b) => rank(a) - rank(b) || versions.indexOf(a) - versions.indexOf(b)) : versions;
  p.versions = ordered.map((v, i) => (v.priority === i + 1 ? v : { ...v, priority: i + 1 }));
  p.model = 2;
  return p;
}

// ---- resolution -------------------------------------------------------------------------------------------------------------
const accountMap = (a: ResolveCtx["accounts"]): Record<string, AudienceAccount> => (Array.isArray(a) ? Object.fromEntries(a.map((x) => [x.id, x])) : a ?? {});
type PageLike = Pick<LpPage, "id" | "sections" | "parts"> & { versions?: PageVersion[]; holdout?: number };

/** Which version a visitor sees, why, and the page they get. Pure. */
export function resolve(page: PageLike, visitor: Visitor = {}, ctx: ResolveCtx = {}): Resolved {
  const accounts = accountMap(ctx.accounts);
  const accountId = visitor.accountId ?? (visitor.token && ctx.tokenToAccount ? ctx.tokenToAccount(visitor.token) ?? undefined : undefined);
  const account = accountId ? accounts[accountId] : undefined;
  const facts: Facts = {
    industry: account?.industry ?? visitor.industry, size: account?.employees ?? visitor.size, title: visitor.title, lists: account?.lists, tier: account?.tier,
    stage: account?.stage, utmSource: visitor.utm?.source, utmCampaign: visitor.utm?.campaign, country: account?.country ?? visitor.country,
  };
  const live = [...(page.versions ?? [])].filter((v) => v.status === "ready" || ctx.preview).sort((a, b) => a.priority - b.priority);
  let match: PageVersion | null = null, matchWhy = "";
  const forced = visitor.version ? live.find((v) => v.id === visitor.version) : undefined;
  if (forced) { match = forced; matchWhy = `Link to the ${forced.name} version`; }
  else for (const v of live) { const w = matchAudience(v.audience, facts); if (w) { match = v; matchWhy = w; break; } }

  const cp = accountId ? ctx.companyPages?.[accountId] : undefined;
  const company = cp && (cp.status === "approved" || (ctx.preview && Object.keys(cp.values ?? {}).length)) ? cp : undefined;
  const pct = page.holdout ?? DEFAULT_HOLDOUT;
  const heldOut = !!match && !company && !accountId && !ctx.preview && !!visitor.cookieId && inHoldout(visitor.cookieId, page.id, pct);
  const shown = heldOut ? null : match;

  const layered = applyOverrides(page.sections, shown, ctx.keepHidden, ctx);
  let sections = layered.sections; const changed = new Set(layered.changed);
  if (company) {
    // Only what was written for the company or edited by a person; tag fields re-fill from the version's words.
    const keep = Object.entries(company.values ?? {}).filter(([id, v]) => v !== "" && (page.parts[id]?.how === "claude" || company.edited?.includes(id)));
    if (keep.length) sections = sections.map((s) => {
      const mine = keep.filter(([id]) => id.startsWith(`${s.id}.`));
      if (!mine.length) return s;
      changed.add(s.id);
      return { ...s, f: { ...s.f, ...Object.fromEntries(mine.map(([id, v]) => [id.slice(s.id.length + 1), v])) } };
    });
  }
  const tags = account && (company || (ctx.preview && accountId)) ? account.tags ?? {} : null;
  if (ctx.fill !== false) sections = sections.map((s) => ({ ...s, f: Object.fromEntries(Object.entries(s.f).map(([k, t]) => [k, fillPart(page.parts[pid(s.id, k)], t, tags)])) }));

  const why = company
    ? `Company page for ${account?.name ?? accountId}${shown ? ` · on the ${shown.name} version (${matchWhy})` : ""}`
    : heldOut ? `Kept on the base page to measure (${pct}% holdout) · would see ${match!.name} (${matchWhy})`
    : shown ? matchWhy
    : accountId && !account ? "Unknown company link · base page"
    : "Matches no version · base page";
  return {
    versionId: company ? `company:${accountId}` : shown ? shown.id : BASE_ID, kind: company ? "company" : shown ? "audience" : "base", why,
    holdout: heldOut, ...(heldOut ? { wouldBe: match!.id } : {}), accountId, account, version: shown, audienceId: shown?.id ?? BASE_ID,
    sections, changed: [...changed], hidden: layered.hidden, tags,
  };
}
/** One field's words with tags filled: the value, else the tag's fallback; a tag with neither swaps in the part's own
 *  fallback when it has one. */
export function fillPart(rule: PartRule | undefined, text: string, tags: Record<string, string> | null): string {
  const f = fillTags(text, tags);
  return f.missing.length && rule?.fallback ? fillTags(rule.fallback, tags).text : f.text;
}

// ---- version edits (validated; used by the API) ----------------------------------------------------------------------------
const FIELDS_OK: CondField[] = ["industry", "size", "title", "list", "tier", "stage", "utm_source", "utm_campaign", "country"];
const clean = (s: unknown, n: number) => String(s ?? "").replace(/<[^>]*>/g, "").replace(/\s+/g, " ").trim().slice(0, n);
/** An audience from untrusted input: known fields only, at most 3 levels, 20 rules each. */
export function cleanAudience(a: any, depth = 0): Audience {
  const rules: (Cond | Audience)[] = [];
  for (const r of Array.isArray(a?.rules) ? a.rules.slice(0, 20) : []) {
    if (Array.isArray(r?.rules)) { if (depth < 2) { const sub = cleanAudience(r, depth + 1); if (sub.rules.length) rules.push(sub); } continue; }
    if (!FIELDS_OK.includes(r?.field)) continue;
    if (r.field === "size") { const min = Number(r.min), max = Number(r.max); const c: Cond = { field: "size", ...(Number.isFinite(min) && min > 0 ? { min } : {}), ...(Number.isFinite(max) && max > 0 ? { max } : {}) }; if (c.min != null || c.max != null) rules.push(c); continue; }
    const values = (Array.isArray(r.values) ? r.values : [r.values]).map((x: unknown) => clean(x, 80)).filter(Boolean).slice(0, 30);
    if (values.length) rules.push({ field: r.field, values });
  }
  return { match: a?.match === "any" ? "any" : "all", rules };
}
