// The canvas editor's model. Pure: every edit the canvas makes goes through these functions, so the
// browser and the checks agree on what an edit writes. The editor holds one `EditModel` (the page's name, base sections
// and audience versions), changes it with these functions (each returns a new model; undo keeps the old ones), and
// autosave sends `savePatch(saved, current)`: only what changed, per field for the page, per section override for each
// version (merged on the server by mergeOverrides; null removes).
//
// ## Where an edit lands
//   Base selected              → the base section's field (everyone who doesn't see a version that overrides it).
//   A version, "Only this one" → that version's override for the field. Writing the base's own words back removes the
//                                override field (so "Changed" goes away by itself).
//   A version, "All versions"  → the base field, and this version's override of that field is dropped (it now follows
//                                Base like the others). Other versions keep their own overrides.
//   Reset to base              → removes this version's override of one field, or of the whole section.
import { FIELDS, sid as newSid, type Kind, type Section } from "./lp";
import { isLayout, layoutsFor } from "./lp-layouts";
import { fillProof, targetOf, type ProofItem } from "./lp-proof";
import { FIRMS } from "./lp-samples";
import { applyOverrides, matchAudience, type Audience, type ResolveCtx, type AudienceAccount, type PageVersion, type SectionOverride } from "./lp-versions";

export type EditModel = { name: string; sections: Section[]; versions: PageVersion[] };
export type Scope = "all" | "only";
export const BASE = "base";

const clone = <T>(x: T): T => structuredClone(x);
const eq = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
/** An override with empty parts removed; null when nothing is left. */
function tidy(o: SectionOverride | undefined, baseHidden = false): SectionOverride | null {
  if (!o) return null;
  const out: SectionOverride = {};
  if (o.fields && Object.keys(o.fields).length) out.fields = o.fields;
  if (o.hidden) out.hidden = true;
  else if (o.hidden === false && baseHidden) out.hidden = false; // shown here though Base hides it
  if (o.proof?.length) out.proof = o.proof;
  if (o.image && (o.image.url || o.image.illo)) out.image = o.image;
  return Object.keys(out).length ? out : null;
}
const setOv = (m: EditModel, v: PageVersion, sid: string, o: SectionOverride | undefined) => { const t = tidy(o, !!m.sections.find((x) => x.id === sid)?.hidden); if (t) v.overrides[sid] = t; else delete v.overrides[sid]; };

/** The words a field shows in a version (its override, else the base's). Base: the base's. */
export function fieldIn(m: EditModel, vid: string, sid: string, key: string): string {
  const s = m.sections.find((x) => x.id === sid); if (!s) return "";
  const v = vid === BASE ? null : m.versions.find((x) => x.id === vid);
  const o = v?.overrides[sid];
  if (key === "illo" && o?.image?.illo) return o.image.illo;
  if (key === "image" && o?.image?.url) return o.image.url;
  return o?.fields?.[key] ?? s.f[key] ?? "";
}
/** What a field's box shows in the right panel: the version's own words, else the proof picked from the library (with
 *  whose proof it is), else the base's. Typing makes the words the version's own; Reset brings the proof back. */
export function fieldShown(m: EditModel, vid: string, sid: string, key: string, proof?: Record<string, ProofItem>): { value: string; from?: string } {
  const s = m.sections.find((x) => x.id === sid); const v = vid === BASE ? null : m.versions.find((x) => x.id === vid);
  if (s && v && proof && v.overrides[sid]?.fields?.[key] === undefined) {
    const pf = fillProof(s.kind, v.overrides[sid]?.proof, proof, targetOf(v.audience, { industries: [v.name] }));
    const w = pf?.fields[key]; const it = pf?.pick.items[0];
    if (w && it) return { value: w, from: it.customer || it.title };
  }
  return { value: fieldIn(m, vid, sid, key) };
}
/** Does this version change the field / the section? */
export const fieldChanged = (m: EditModel, vid: string, sid: string, key: string) => {
  const o = m.versions.find((x) => x.id === vid)?.overrides[sid];
  return !!o && (o.fields?.[key] !== undefined || (key === "illo" && !!o.image?.illo) || (key === "image" && !!o.image?.url));
};
export const sectionChanged = (m: EditModel, vid: string, sid: string) => !!m.versions.find((x) => x.id === vid)?.overrides[sid];

/** Write one field. `vid` = BASE or a version id; `scope` matters only for a version. */
export function writeField(m0: EditModel, vid: string, sid: string, key: string, value: string, scope: Scope = "only"): EditModel {
  const m = clone(m0);
  const s = m.sections.find((x) => x.id === sid); if (!s) return m0;
  const v = vid === BASE ? null : m.versions.find((x) => x.id === vid);
  // Pictures in a version live in override.image (url / illo), the rest in override.fields.
  const pic = key === "illo" ? "illo" : key === "image" ? "url" : null;
  if (!v || scope === "all") {
    s.f[key] = value;
    if (v) { const o = v.overrides[sid]; if (o) { if (o.fields) delete o.fields[key]; if (pic && o.image) delete o.image[pic]; setOv(m, v, sid, o); } }
    return m;
  }
  const o: SectionOverride = v.overrides[sid] ?? {};
  if (pic) {
    const img = { ...(o.image ?? {}) };
    if (value === (s.f[key] ?? "")) delete img[pic]; else img[pic] = value;
    o.image = img;
  } else {
    const f = { ...(o.fields ?? {}) };
    if (value === (s.f[key] ?? "")) delete f[key]; else f[key] = value;
    o.fields = f;
  }
  setOv(m, v, sid, o);
  return m;
}
/** Reset to base: one field, or the whole section when `key` is omitted. */
export function resetToBase(m0: EditModel, vid: string, sid: string, key?: string): EditModel {
  if (vid === BASE) return m0;
  const m = clone(m0);
  const v = m.versions.find((x) => x.id === vid); if (!v?.overrides[sid]) return m0;
  if (!key) { delete v.overrides[sid]; return m; }
  const o = v.overrides[sid]!;
  if (o.fields) delete o.fields[key];
  if (key === "illo" && o.image) delete o.image.illo;
  if (key === "image" && o.image) delete o.image.url;
  setOv(m, v, sid, o);
  return m;
}
/** Hide or show a section: for everyone (base), or only in one version. */
export function setHidden(m0: EditModel, vid: string, sid: string, hidden: boolean): EditModel {
  const m = clone(m0);
  if (vid === BASE) { const s = m.sections.find((x) => x.id === sid); if (!s) return m0; if (hidden) s.hidden = true; else delete s.hidden; return m; }
  const v = m.versions.find((x) => x.id === vid); if (!v) return m0;
  // Showing a section Base hides writes hidden: false (this version only); otherwise the flag is simply removed.
  const bh = !!m.sections.find((x) => x.id === sid)?.hidden;
  const o = { ...(v.overrides[sid] ?? {}) }; if (hidden) o.hidden = true; else if (bh) o.hidden = false; else delete o.hidden;
  setOv(m, v, sid, o);
  return m;
}
/** Pick proof from the library for a section in one version (case / logos / quote / numbers). Empty = auto (the closest
 *  approved items for the version's audience, lib/lp-proof.ts pickFor). Logos take up to 6. */
export function setProof(m0: EditModel, vid: string, sid: string, ids: string[]): EditModel {
  if (vid === BASE) return m0;
  const m = clone(m0); const v = m.versions.find((x) => x.id === vid); if (!v) return m0;
  const o = { ...(v.overrides[sid] ?? {}) }; if (ids.length) o.proof = ids.slice(0, 6); else delete o.proof;
  setOv(m, v, sid, o);
  return m;
}
export const isHidden = (m: EditModel, vid: string, sid: string) => {
  const h = vid === BASE ? undefined : m.versions.find((x) => x.id === vid)?.overrides[sid]?.hidden;
  return h ?? !!m.sections.find((x) => x.id === sid)?.hidden;
};

/** Move a section (the order is the page's, shared by every version). */
export function moveSection(m0: EditModel, sid: string, to: number): EditModel {
  const m = clone(m0); const i = m.sections.findIndex((x) => x.id === sid); if (i < 0) return m0;
  const [s] = m.sections.splice(i, 1); m.sections.splice(Math.max(0, Math.min(m.sections.length, to)), 0, s!);
  return m;
}
/** Add a section (to the base, so every version has it) after `after` (or at the end). */
export function addSection(m0: EditModel, kind: Kind, after?: string, brand = "Your company", layout?: string): { model: EditModel; id: string } {
  const m = clone(m0); const s: Section = { id: newSid(), kind, f: sampleFields(kind, brand), ...(layout && isLayout(kind, layout) ? { layout } : {}) };
  const i = after ? m.sections.findIndex((x) => x.id === after) : -1;
  m.sections.splice(i >= 0 ? i + 1 : m.sections.length, 0, s);
  return { model: m, id: s.id };
}
export function removeSection(m0: EditModel, sid: string): EditModel {
  const m = clone(m0); m.sections = m.sections.filter((x) => x.id !== sid);
  for (const v of m.versions) delete v.overrides[sid];
  return m;
}
export function setVersion(m0: EditModel, vid: string, p: Partial<Pick<PageVersion, "name" | "color" | "status" | "accent" | "edition" | "audience">>): EditModel {
  const m = clone(m0); const v = m.versions.find((x) => x.id === vid); if (!v) return m0;
  Object.assign(v, p);
  if (p.accent === undefined && "accent" in p) delete v.accent;
  return m;
}

/** The sections a version shows (the canvas renders these), with what it changed and hid. */
export const versionView = (m: EditModel, vid: string, lib?: Pick<ResolveCtx, "proof" | "ebooks">) => applyOverrides(m.sections, vid === BASE ? null : m.versions.find((x) => x.id === vid) ?? null, true, lib);

// ---- autosave: only what changed -------------------------------------------------------------------------------------------
export type OverridePatch = { fields?: Record<string, string | null>; hidden?: boolean | null; proof?: string[]; image?: { url?: string; illo?: string } | null };
export type VersionPatch = { name?: string; color?: string; status?: "draft" | "ready"; accent?: string | null; edition?: string | null; audience?: Audience; overrides?: Record<string, OverridePatch | null> };
export type SavePatch = { page?: { name?: string; sections?: Section[] }; versions: Record<string, VersionPatch> };

/** What to send so the server ends up at `cur`, given it has `saved`. Versions are created/deleted by their own calls. */
export function savePatch(saved: EditModel, cur: EditModel): SavePatch {
  const out: SavePatch = { versions: {} };
  const page: NonNullable<SavePatch["page"]> = {};
  if (saved.name !== cur.name) page.name = cur.name;
  if (!eq(saved.sections, cur.sections)) page.sections = cur.sections;
  if (Object.keys(page).length) out.page = page;
  for (const v of cur.versions) {
    const was = saved.versions.find((x) => x.id === v.id); if (!was) continue;
    const p: VersionPatch = {};
    if (was.name !== v.name) p.name = v.name;
    if (was.color !== v.color) p.color = v.color;
    if (was.status !== v.status) p.status = v.status;
    if ((was.accent ?? null) !== (v.accent ?? null)) p.accent = v.accent ?? null;
    if ((was.edition ?? null) !== (v.edition ?? null)) p.edition = v.edition ?? null;
    if (!eq(was.audience, v.audience)) p.audience = v.audience;
    const ov: Record<string, OverridePatch | null> = {};
    for (const sid of new Set([...Object.keys(was.overrides), ...Object.keys(v.overrides)])) {
      const a = was.overrides[sid], b = v.overrides[sid];
      if (eq(a, b)) continue;
      if (!b) { ov[sid] = null; continue; }
      const fields: Record<string, string | null> = {};
      for (const k of new Set([...Object.keys(a?.fields ?? {}), ...Object.keys(b.fields ?? {})])) if (a?.fields?.[k] !== b.fields?.[k]) fields[k] = b.fields?.[k] ?? null;
      const o: OverridePatch = {};
      if (Object.keys(fields).length) o.fields = fields;
      if (a?.hidden !== b.hidden) o.hidden = b.hidden ?? null;
      if (!eq(a?.proof, b.proof)) o.proof = b.proof ?? [];
      if (!eq(a?.image, b.image)) o.image = b.image && (b.image.url || b.image.illo) ? b.image : null;
      ov[sid] = o;
    }
    if (Object.keys(ov).length) p.overrides = ov;
    if (Object.keys(p).length) out.versions[v.id] = p;
  }
  return out;
}
export const patchEmpty = (p: SavePatch) => !p.page && !Object.keys(p.versions).length;

// ---- audiences in plain words: the + Add version rule builder ----------------------------------------------------------------
/** How many of these accounts an audience reaches (the "≈ N of your target companies" badge). Browser-side, no queries. */
export function reach(a: Audience, accounts: AudienceAccount[]): number {
  if (!a.rules.length) return 0;
  return accounts.filter((x) => matchAudience(a, { industry: x.industry, size: x.employees, lists: x.lists, tier: x.tier, stage: x.stage, country: x.country })).length;
}

// ---- sample words for a new section (the section library) --------------------------------------------------------------------
/** Sample words for a new section: every field any of the kind's layouts uses, so a layout swap never shows an empty box.
 *  US B2B words with made-up companies; the customer replaces them. */
export function sampleFields(kind: Kind, you = "Your company"): Record<string, string> {
  // Neutral B2B samples with made-up companies, clearly words to replace.
  const logos = FIRMS.slice(0, 8).join("\n");
  const S: Partial<Record<Kind, Record<string, string>>> = {
    nav: { links: "Overview | #top\nHow it works | #how\nCustomers | #story\nPricing | #pricing", button: "Book a demo", link: "#form", notice: "New: the 2026 benchmark report is out" },
    hero: { eyebrow: "For teams like {{company.name|yours}}", headline: "Your headline that names", accent: "the outcome", sub: `${you} puts your work, owners and alerts in one place, so nothing slips and your team gets hours back every week.`, button: "Book a demo", link: "#form", button2: "See how it works", link2: "#how",
      note: "No credit card · Set up in a day", shot_title: "This quarter", kpis: "$1.2M | Saved this year\n37 | Due this month\n98% | On time",
      rows: "Q4 planning review | Due Dec 4 | Review | warn\nVendor onboarding | Approved Monday | Done | ok\nBudget sign-off | Waiting on 2 people | Risk | risk",
      points: "A 20-minute walkthrough on your own data\nPricing for your team size\nA plan to go live in 30 days", form_title: "Book your demo", fields: "Work email\nCompany\nTeam size (1–50 / 51–500 / 500+)",
      stats: "80% | Less manual work\n$2.4M | Saved last year\n10x | More handled per person\n450+ | Teams on board", logos, partner: "{{company.name|Your company}}", video: "", meta: "2026 · 32 pages" },
    logos: { title: "Trusted by 2,000+ teams at", names: logos, quote: "We cut our busywork in half in the first quarter.", who: "Sarah Chen · VP Operations, Larkspur Labs" },
    case: { label: "Customer story", title: "How Larkspur Labs got 9 hours back a week", body: "Larkspur’s team of four was doing the same work by hand every week. Six weeks after switching, every task had an owner and a date.", quote: "We stopped finding out about problems after they happened.", who: "Sarah Chen · VP Operations, Larkspur Labs", stats: "4 days → 9 hrs | per week of work\n1,900 | requests a year\n$310K | saved in year one\n68% | faster",
      before: "Work tracked in spreadsheets\nFour days for one weekly report\nDeadlines missed every quarter", after: "Every task with an owner and a date\nThe weekly report done in 9 hours\nZero missed deadlines in 2026",
      cases: "Larkspur Labs | 68% | less manual work in the first quarter\nTallwood Health | $310K | saved in year one\nQuarry Lane | 0 | missed deadlines since launch" },
    asset: { edition: "", title: "The 2026 benchmark report", items: "Benchmarks from 400 US teams\nThe 12 habits of the top 10%\nA 30-day plan you can copy", meta: "2026 · 30 pages", form_title: "Get the report", fields: "Work email\nCompany", button: "Send me the report", note: "" },
    problem: { title: "The problem your buyer feels", body: "Work lives in inboxes and spreadsheets. Deadlines pass without anyone seeing them, and every slip costs the business real money." },
    benefits: { title: `Why teams pick ${you}`, sub: "Everything your team needs, nothing it doesn’t.", items: "Find everything | One place, with owners and dates\nNever miss a date | Alerts before every deadline\nSee what you spend | By team, vendor and quarter\nAudit-ready | A full trail for every change" },
    steps: { title: "How it works", items: "Connect | Bring your data in with a click\nReview | See what needs a look today\nAct | Fix it before it costs you" },
    quote: { quote: "We cut our busywork in half in the first quarter, and nobody on the team wants to go back.", who: "Sarah Chen · VP Operations, Larkspur Labs", image: "", title: "Teams that made the switch",
      items: "We cut our busywork in half in the first quarter. | Sarah Chen · VP Operations, Larkspur Labs\nThe first tool our ops and finance teams both like. | Marcus Reed · CFO, Copperline\nSet up in an afternoon. Paid for itself in the first quarter. | Rachel Foster · Head of Operations, Quarry Lane\nEvery deadline has an owner now. That alone was worth it. | Dan Brooks · COO, Ashgrove Partners\nOur auditors asked how we got so organized. | Lena Ortiz · Controller, Bluehaven Insurance\nFinally one list the whole company trusts. | Jordan Kim · CEO, Pinewick" },
    compare: { title: `${you} vs the old way`, them: "Spreadsheets", rows: "Alerts before every deadline | ✓ | –\nOne list for every team | ✓ | –\nAudit trail | ✓ | –\nSet up in a day | ✓ | ✓" },
    numbers: { title: "Results our customers see", items: "68% | less manual work\n$2.4M | saved last year\n0 | missed deadlines\n9 hrs | back each week" },
    speakers: { title: "Speakers", when: "Thursday, Dec 4 · 1 pm ET", items: "Sarah Chen | VP Operations, Larkspur Labs\nMarcus Reed | CFO, Copperline" },
    takeaways: { title: "What you’ll get", items: "A walkthrough on your own data\nPricing for your team size\nA plan to go live in 30 days" },
    form: { title: "Book your demo", fields: "Work email\nCompany\nTeam size", button: "Book a demo", note: "We reply within one business day." },
    calendar: { title: "Talk it through", who: "your account lead", link: "", button: "Book a time" },
    tour: { title: "See it in 2 minutes", link: "", button: "Open the tour" },
    cta: { title: "See it on your own data", button: "Book a demo", link: "#form", sub: "A 20-minute walkthrough. No slides, no pressure.", button2: "Talk to sales", link2: "#book", fields: "Work email", note: "No credit card needed." },
    faq: { title: "Common questions", items: "How long does it take to start? | Most teams are live in a week.\nDoes it work with our tools? | Yes, it connects to Salesforce, HubSpot, Slack and the rest of the tools you use.\nHow is pricing set? | Per team, billed yearly. Book a demo for a quote.\nIs our data secure? | SOC 2 Type II, SSO and encryption at rest come standard." },
    pricing: { title: "Simple pricing that scales with you", sub: "Every plan includes onboarding and support from a real person.", note: "Prices in USD, billed yearly. Need more than 500 seats? Talk to sales.",
      plans: "Starter | $49 | per user / month | Up to 10 users; Core reports; Email support | Start free\nGrowth | $99 | per user / month | Unlimited users; Automations and alerts; Salesforce and HubSpot sync; Priority support | Book a demo | featured\nEnterprise | Custom | billed yearly | SSO and SCIM; Dedicated success manager; Custom contracts and SLAs | Talk to sales" },
    footer: { tagline: `${you} helps teams close the loop on every deal.`, links: "Product | Overview | #top\nProduct | Pricing | #pricing\nProduct | Integrations | #how\nCompany | About | /about\nCompany | Careers | /careers\nCompany | Contact | /contact\nResources | Customer stories | #story\nResources | Help center | /help",
      legal: `© 2026 ${you}, Inc. All rights reserved.`, legal_links: "Privacy | /privacy\nTerms | /terms", social: "https://www.linkedin.com/company/example\nhttps://x.com/example\nhttps://www.youtube.com/@example", title: "Ready when you are.", button: "Book a demo", link: "#form" },
    video: { title: `See ${you} in 2 minutes`, sub: "A quick tour of the parts your team will use every day.", link: "", image: "", length: "2:14", button: "Watch the tour" },
  };
  return Object.fromEntries(Object.entries(S[kind] ?? {}).filter(([k, v]) => v !== "" && FIELDS[kind].some((f) => f.key === k)));
}
/** Swap a section's layout in place (Base; one undo step). Versions keep their own words and the same layout. Fields the
 *  new layout uses that are still empty are filled: hero logos and numbers from the page's own logo strip and numbers,
 *  the rest from the sample words. Nothing is ever removed. */
export function setLayout(m0: EditModel, sid: string, layout: string, you = "Your company"): EditModel {
  const s0 = m0.sections.find((x) => x.id === sid); if (!s0 || !isLayout(s0.kind, layout)) return m0;
  const m = clone(m0); const s = m.sections.find((x) => x.id === sid)!;
  s.layout = layout;
  const def = layoutsFor(s.kind).find((l) => l.key === layout)!;
  const sample = sampleFields(s.kind, you);
  const from = (kind: Kind, key: string) => m.sections.find((x) => x.kind === kind)?.f[key]?.trim() || "";
  for (const k of def.uses) {
    if ((s.f[k] ?? "").trim() || k === "image" || k === "video" || k === "illo" || k === "link" || k === "link2") continue;
    const own = s.kind === "hero" && k === "logos" ? from("logos", "names") : s.kind === "hero" && k === "stats" ? from("numbers", "items") || from("case", "stats") : "";
    const v = own || sample[k] || ""; if (v) s.f[k] = v;
  }
  return m;
}
export { layoutsFor, layoutOf, usesField } from "./lp-layouts";
/** The section library: each kind with its plain name and the group it sits in. */
export const LIBRARY: { group: string; kinds: Kind[] }[] = [
  { group: "Top", kinds: ["nav", "hero"] },
  { group: "Proof", kinds: ["logos", "case", "quote", "numbers", "video"] },
  { group: "Explain", kinds: ["problem", "benefits", "steps", "compare", "faq"] },
  { group: "Convert", kinds: ["asset", "form", "pricing", "calendar", "tour", "speakers", "takeaways", "cta"] },
  { group: "Bottom", kinds: ["footer"] },
];
