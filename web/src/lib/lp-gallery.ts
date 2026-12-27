// The Pages screens' logic: the Pages grid, New page, Company pages and Preview as. Pure, so checks run it without a
// browser. Works on the page model the screen loads once (GET /api/abm/lp/pages/<id>); rendering is lib/lp-render.ts
// with the same options the hosted page uses (pageDocument).
import type { LpAccount, LpPage, LpVersion, Section } from "./lp";
import type { Brand, RenderOpts } from "./lp-render";
import { BASE_COLOR, BASE_ID, COMPANY_COLOR, resolve, type AudienceAccount, type PageVersion, type ResolveCtx, type Resolved } from "./lp-versions";
import { TAG, TAG_RE } from "./abm-lp-tags";
import { TYPES } from "./lp-examples";

export type Acc = Omit<LpAccount, "facts"> & { facts?: number; tier?: string; lists?: string[] };
export type CompanyStat = { views: number; last: string | null; fills: number; meeting?: string };
/** What GET /api/abm/lp/pages/<id> returns (the parts these screens read). */
export type PageModel = {
  page: LpPage; versions: LpVersion[]; brand: Brand; accounts: Acc[]; url: string; links: Record<string, string>;
  stats?: { views: number; byAccount: Record<string, CompanyStat>; sample?: boolean; meetings?: { crm: boolean; n: number } };
  /** The proof library and ebooks, when the model carries them (lib/lp-proof.ts, lib/lp-ebook.ts): resolve fills from them. */
  proof?: ResolveCtx["proof"]; ebooks?: ResolveCtx["ebooks"];
};
export type Target = { kind: "company"; id: string } | { kind: "audience"; id: string } | { kind: "base" };

// ---- resolving --------------------------------------------------------------------------------------------------------
export const toAud = (a: Acc): AudienceAccount => ({ id: a.id, name: a.name, domain: a.domain, industry: a.industry, employees: a.employees, stage: a.stage,
  ...(a.tier ? { tier: a.tier } : {}), ...(a.lists?.length ? { lists: a.lists } : {}), ...(a.tags?.["company.country"] ? { country: a.tags["company.country"] } : {}), tags: a.tags });
type Ctx = { accounts: AudienceAccount[]; companyPages: Record<string, LpVersion> };
const ctxCache = new WeakMap<PageModel, Ctx>();
function ctxOf(m: PageModel): Ctx {
  let c = ctxCache.get(m);
  if (!c) { c = { accounts: m.accounts.map(toAud), companyPages: Object.fromEntries(m.versions.map((v) => [v.accountId, v])) }; ctxCache.set(m, c); }
  return c;
}
/** What a company, an audience or "no match" sees, as a signed-in preview (drafts and written company pages count). */
export function resolveFor(m: PageModel, t: Target): Resolved {
  const c = ctxOf(m);
  const visitor = t.kind === "company" ? { accountId: t.id } : t.kind === "audience" ? { version: t.id } : {};
  return resolve(m.page, visitor, { accounts: c.accounts, companyPages: c.companyPages, preview: true, fill: false, ...(m.proof ? { proof: m.proof } : {}), ...(m.ebooks ? { ebooks: m.ebooks } : {}) });
}
/** The renderer's input for a resolved page: the same options the hosted page uses. */
export function renderInput(m: Pick<PageModel, "page" | "brand">, r: Resolved): { sections: Section[]; brand: Brand; opts: RenderOpts } {
  const acc = r.kind === "company" && r.account ? { name: r.account.name, domain: r.account.domain, logo: r.account.tags?.["company.logo"] } : null;
  return { sections: r.sections, brand: m.brand, opts: { tags: r.tags, tagMode: "fill", parts: m.page.parts, version: r.version, account: acc, form: { action: "#", disabled: true } } };
}
/** The base page of a page from the list (no accounts): what everyone else sees. */
export function baseInput(page: LpPage, brand: Brand) {
  return renderInput({ page, brand }, resolve(page, {}, { preview: true, fill: false }));
}

// ---- versions as chips --------------------------------------------------------------------------------------------------
export type Chip = { id: string; name: string; letter: string; color: string };
export const BASE_CHIP: Chip = { id: BASE_ID, name: "Base", letter: "B", color: BASE_COLOR };
export const chipOf = (page: Pick<LpPage, "versions">, id: string): Chip => {
  const v = (page.versions ?? []).find((x) => x.id === id);
  return v ? { id: v.id, name: v.name, letter: v.letter, color: v.color } : BASE_CHIP;
};

// ---- company cards ------------------------------------------------------------------------------------------------------
export type StatusKey = "live" | "approved" | "approve" | "look" | "writing";
export const STATUS_LABEL: Record<StatusKey, string> = { live: "Live", approved: "Approved", approve: "To approve", look: "Needs a look", writing: "Writing…" };
export const STATUS_TONE: Record<StatusKey, "good" | "warn" | "acc" | "mute"> = { live: "good", approved: "good", approve: "acc", look: "warn", writing: "mute" };
export type CompanyRow = {
  account: Acc; cp: LpVersion; status: StatusKey; reason?: string; version: Chip; why: string;
  views: number; last: string | null; fills: number; link?: string;
  /** Its meeting's source ("CRM deal", "Calendar booking", "Clicked Book a time"), when one followed its first view. */
  meeting?: string;
};
/** One company page's state, in a word, and why it needs a look. */
export function statusOf(cp: LpVersion, page: Pick<LpPage, "status" | "parts">): { status: StatusKey; reason?: string } {
  if (cp.status === "writing") return { status: "writing" };
  if (cp.status === "waiting") return { status: "look", reason: "Waiting for your Claude" };
  if (cp.status === "failed") return { status: "look", reason: cp.error?.split("·")[0]?.trim() || "Couldn’t write it" };
  if (cp.status === "approved") return { status: page.status === "live" ? "live" : "approved" };
  if (cp.flags?.length) return { status: "look", reason: cp.flags[0]!.split("·")[0]!.trim() };
  const written = Object.entries(page.parts ?? {}).filter(([, r]) => r.how === "claude").some(([id]) => (cp.values?.[id] ?? "").trim());
  const wants = Object.values(page.parts ?? {}).some((r) => r.how === "claude");
  if (wants && !written) return { status: "look", reason: "No research found" };
  return { status: "approve" };
}
/** Every company page on this page, with what its card shows. Order: needs a look, to approve, then the rest by views. */
export function companyRows(m: PageModel): CompanyRow[] {
  const byId = new Map(m.accounts.map((a) => [a.id, a]));
  const rank: Record<StatusKey, number> = { look: 0, approve: 1, writing: 2, live: 3, approved: 3 };
  return m.versions.flatMap((cp) => {
    const account = byId.get(cp.accountId);
    if (!account) return [];
    const r = resolveFor(m, { kind: "company", id: account.id });
    const st = statusOf(cp, m.page); const s = m.stats?.byAccount[account.id];
    return [{ account, cp, ...st, version: chipOf(m.page, r.audienceId), why: r.why, views: s?.views ?? 0, last: s?.last ?? null, fills: s?.fills ?? 0, link: m.links[account.id], ...(s?.meeting ? { meeting: s.meeting } : {}) }];
  }).sort((a, b) => rank[a.status] - rank[b.status] || b.views - a.views || a.account.name.localeCompare(b.account.name));
}
export type Filter = { version?: string; status?: StatusKey | "viewed" | ""; q?: string };
export function filterRows(rows: CompanyRow[], f: Filter): CompanyRow[] {
  const q = (f.q ?? "").trim().toLowerCase();
  return rows.filter((r) => (!f.version || r.version.id === f.version)
    && (!f.status || (f.status === "viewed" ? r.views > 0 : f.status === "approved" ? r.status === "approved" || r.status === "live" : r.status === f.status))
    && (!q || r.account.name.toLowerCase().includes(q) || (r.account.domain ?? "").toLowerCase().includes(q)));
}
/** `crm`: a CRM is synced (meetings can be counted). Without one and with no meeting found, the card says "Form fills". */
export function statsOf(rows: CompanyRow[], crm = false) {
  const viewed = rows.filter((r) => r.views > 0).length;
  const sent = rows.filter((r) => r.status === "live" || r.status === "approved").length;
  return { pages: rows.length, viewed, viewedOf: sent ? Math.round((viewed / sent) * 100) : 0, booked: rows.filter((r) => r.fills > 0).length,
    met: rows.filter((r) => r.meeting).length, meetingsReal: crm || rows.some((r) => r.meeting),
    metBy: rows.reduce<Record<string, number>>((o, r) => (r.meeting ? { ...o, [r.meeting]: (o[r.meeting] ?? 0) + 1 } : o), {}), look: rows.filter((r) => r.status === "look").length,
    toApprove: rows.filter((r) => r.status === "approve").length };
}
/** "Viewed today", "Viewed 3 days ago", "Not viewed". */
export function lastSeen(iso: string | null, now = new Date()): string {
  if (!iso) return "Not viewed";
  const d = Math.floor((now.getTime() - new Date(iso).getTime()) / 86_400_000);
  return d <= 0 ? "Viewed today" : d === 1 ? "Viewed yesterday" : d < 30 ? `Viewed ${d} days ago` : `Viewed ${new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" })}`;
}

// ---- preview ------------------------------------------------------------------------------------------------------------
export type Missing = { text: string; fix: string; label: string };
/** What a company's preview is missing, as small amber badges with where to fix it. */
export function missingOf(m: PageModel, r: Resolved, t: Target): Missing[] {
  if (t.kind !== "company" || !r.account) return [];
  const out: Missing[] = [];
  const acctFix = r.account.id.startsWith("co_") ? `/pages/${m.page.id}/companies?q=${encodeURIComponent(r.account.name)}` : `/abm/accounts/${r.account.id}`;
  const cp = m.versions.find((v) => v.accountId === r.account!.id);
  if (!cp) out.push({ text: "No company page yet · on its version’s words", fix: `/pages/${m.page.id}/companies`, label: "Write it" });
  else { const st = statusOf(cp, m.page); if (st.status === "look") out.push({ text: st.reason ?? "Needs a look", fix: `/pages/${m.page.id}/companies?q=${encodeURIComponent(r.account.name)}`, label: "Fix" }); }
  if (!r.account.tags?.["company.logo"]) out.push({ text: "No logo found, using name", fix: acctFix, label: "Fix" });
  const empty = new Set<string>();
  for (const s of r.sections) for (const t0 of Object.values(s.f)) for (const x of String(t0 ?? "").matchAll(TAG_RE)) if (!r.tags?.[x[1]!]?.trim()) empty.add(x[1]!);
  for (const k of [...empty].slice(0, 2)) out.push({ text: `No ${TAG[k]?.label.toLowerCase() ?? k}, using the fallback`, fix: acctFix, label: "Fix" });
  return out;
}
/** The address that page shows for this target, as the visitor would get it. */
export function addressOf(m: PageModel, t: Target): string {
  if (t.kind === "company") return m.links[t.id] ?? m.url;
  if (t.kind === "audience") return `${m.url}?v=${encodeURIComponent(t.id)}`;
  return m.url;
}
export type PickEntry = { t: Target; key: string; name: string; sub: string; chip: Chip; logo?: string };
/** The "Viewing as" list: companies with a page first, then other accounts, each audience, and no match. */
export function pickerEntries(m: PageModel): PickEntry[] {
  const withPage = new Set(m.versions.map((v) => v.accountId));
  const accs = [...m.accounts].sort((a, b) => Number(withPage.has(b.id)) - Number(withPage.has(a.id)));
  const companies = accs.slice(0, 400).map((a): PickEntry => {
    const r = resolveFor(m, { kind: "company", id: a.id });
    return { t: { kind: "company", id: a.id }, key: `c:${a.id}`, name: a.name, sub: a.domain ?? "", chip: chipOf(m.page, r.audienceId), logo: a.tags?.["company.logo"] };
  });
  const auds = (m.page.versions ?? []).map((v: PageVersion): PickEntry => ({ t: { kind: "audience", id: v.id }, key: `v:${v.id}`, name: `${v.name} audience`, sub: v.status === "draft" ? "Draft" : "Anyone who matches", chip: chipOf(m.page, v.id) }));
  return [...companies, ...auds, { t: { kind: "base" }, key: "base", name: "No match (Base)", sub: "Everyone else", chip: BASE_CHIP }];
}
export const keyOf = (t: Target) => (t.kind === "company" ? `c:${t.id}` : t.kind === "audience" ? `v:${t.id}` : "base");
export const targetOf = (key: string | null | undefined): Target | null => {
  if (!key) return null;
  if (key === "base") return { kind: "base" };
  const [k, id] = [key.slice(0, 2), key.slice(2)];
  return id && k === "c:" ? { kind: "company", id } : id && k === "v:" ? { kind: "audience", id } : null;
};
/** "Sees Manufacturing · Industry is Manufacturing". */
export function seesLine(m: PageModel, r: Resolved): { chip: Chip; text: string } {
  const chip = r.kind === "company" ? { ...chipOf(m.page, r.audienceId), color: r.audienceId === BASE_ID ? COMPANY_COLOR : chipOf(m.page, r.audienceId).color } : chipOf(m.page, r.versionId);
  const name = r.kind === "company" ? `${r.audienceId === BASE_ID ? "Base" : chipOf(m.page, r.audienceId).name} + their company page` : r.kind === "audience" ? chip.name : "Base";
  return { chip, text: `Sees ${name}` };
}

// ---- new page ---------------------------------------------------------------------------------------------------------------
/** The layout a brief most likely wants (a key of TEMPLATES), from its words. The type chip picked wins over this. */
export function templateForBrief(brief: string): string {
  const b = brief.toLowerCase();
  const has = (...w: string[]) => w.some((x) => b.includes(x));
  if (has("webinar", "event", "session", "summit", "meetup")) return "webinar";
  if (has("switch", " vs ", "versus", "alternative", "migrate from")) return "switch";
  if (has("roi", "business case", "calculator", "savings")) return "roi";
  if (has("ebook", "e-book", "report", "playbook", "guide", "whitepaper", "download", "checklist")) return "report";
  if (has("customer story", "case study", "success story")) return "story";
  if (has("1:1", "one account", "for each account", "abm", "account page", "named account")) return "one";
  if (has("trial", "try it", "sign up free", "start free", "tour")) return "try";
  return "demo";
}
/** The template behind a gallery type ("campaign" → "demo"). */
export const baseOfType = (type: string) => TYPES.find((t) => t.key === type)?.base ?? "demo";
