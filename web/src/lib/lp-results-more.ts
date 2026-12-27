// Results extras: meetings by source, CRM deal → account matching, and how far each company read. Pure; the server
// fills them (pipeline/abm-lp/results.ts) on top of lib/lp-results.ts's PageResults, the screen shows them.
//   • A meeting = the first, after the company's first page view, of: a CRM deal created, a CRM meeting, a calendar
//     booking from someone at its website, a click on the page's booking link. Without a CRM synced, "Form fills" is
//     the honest word for the rest.
//   • Deals → accounts: the CRM company id the ABM account carries, then the website, then the normalized name.
//   • Read to: the furthest section seen (the page's one hide-time beacon event), named like the editor names sections.
import { KIND_LABEL, type Kind } from "./lp";
import type { CompanyRow, PageResults } from "./lp-results";

export type MeetingSource = "deal" | "meeting" | "booking" | "click";
export const MEETING_LABEL: Record<MeetingSource, string> = { deal: "CRM deal", meeting: "CRM meeting", booking: "Calendar booking", click: "Clicked Book a time" };
export const MEETING_HINT: Record<MeetingSource, string> = {
  deal: "A deal at this company was created in your CRM after its first page view",
  meeting: "A meeting with this company was logged in your CRM after its first page view",
  booking: "Someone at this company booked through your calendar after its first page view",
  click: "Someone clicked the page's booking link",
};
export type Meeting = { source: MeetingSource; label: string; at: string };
export type MeetingsSummary = {
  /** A CRM is synced to the warehouse (deals and meetings can count). */
  crm: boolean;
  /** Companies with a meeting, and how many by source. */
  n: number; by: Partial<Record<MeetingSource, number>>;
  /** Companies whose people filled the page's form. */
  fills: number;
};
export type CompanyRowMore = CompanyRow & { readTo?: string; readToId?: string; seen?: number; sections?: number; meeting?: Meeting };
export type PageResultsMore = Omit<PageResults, "companyRows"> & { companyRows: CompanyRowMore[]; meetings: MeetingsSummary };

/** The card's title and hover: "Meetings" when a real source can count them, else honest "Form fills". */
export function meetingsCard(m: MeetingsSummary): { k: string; v: number; hint: string } {
  const parts = (Object.keys(MEETING_LABEL) as MeetingSource[]).filter((s) => m.by[s]).map((s) => `${MEETING_LABEL[s]}: ${m.by[s]}`);
  if (m.crm || m.n) return { k: "Meetings", v: m.n, hint: `${parts.length ? parts.join(" · ") : "None yet"}. Counted once per company, after its first page view.${m.crm ? "" : " Connect your CRM to count its deals and meetings."}` };
  return { k: "Form fills", v: m.fills, hint: "Companies whose people filled the form. No CRM connected, so meetings can’t be counted yet." };
}

// ---- matching ---------------------------------------------------------------------------------------------------------------
const SUFFIX = /\b(the|inc|incorporated|llc|l\.l\.c|ltd|limited|corp|corporation|co|company|plc|gmbh|ag|sa|nv|bv|pty|holdings?|group|technologies|technology)\b/g;
/** "The Parker-Hannifin Corp." → "parker hannifin". */
export const normName = (s: unknown) => String(s ?? "").toLowerCase().replace(/&/g, " and ").replace(/[^a-z0-9 ]+/g, " ").replace(SUFFIX, " ").replace(/\s+/g, " ").trim();
export const hostOf = (d: unknown) => String(d ?? "").trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").split(/[/?#]/)[0]!;
export type MatchAccount = { id: string; name: string; domain?: string; crmId?: string; zohoId?: string; emails?: string[] };
/** A calendar booking: the attendee's email (and its domain) and the company they typed on the booking form. */
export type Booking = { dom: string; email?: string | null; company?: string | null; t: number };
/** Free mailboxes: their domain says nothing about the company. */
export const PERSONAL_MAIL = /^(gmail|googlemail|outlook|hotmail|live|msn|yahoo|ymail|icloud|me|mac|aol|proton|protonmail|pm|gmx|mail|zohomail|yandex|fastmail|hey|tutanota|comcast|att|verizon|sbcglobal)\.[a-z.]+$/;
/** Index the target accounts once; `match` finds a booking's account: the attendee is one of the account's people (by email),
 *  else their work email's website, else the company they typed (normalized name; two accounts with one name never match). */
export function bookingMatcher(accounts: MatchAccount[]) {
  const byEmail = new Map<string, string>(), byHost = new Map<string, string>(), byName = new Map<string, string | null>();
  for (const a of accounts) {
    for (const e of a.emails ?? []) byEmail.set(e.trim().toLowerCase(), a.id);
    const h = hostOf(a.domain); if (h) byHost.set(h, a.id);
    const n = normName(a.name); if (n.length >= 2) byName.set(n, byName.has(n) && byName.get(n) !== a.id ? null : a.id);
  }
  return (b: Pick<Booking, "dom" | "email" | "company">): { id: string; by: "email" | "website" | "company" } | null => {
    const e = String(b.email ?? "").trim().toLowerCase(); const id = e ? byEmail.get(e) : undefined; if (id) return { id, by: "email" };
    const h = hostOf(b.dom || e.split("@")[1]); if (h && !PERSONAL_MAIL.test(h) && byHost.has(h)) return { id: byHost.get(h)!, by: "website" };
    const n = normName(b.company); const c = n.length >= 2 ? byName.get(n) : undefined;
    return c ? { id: c, by: "company" } : null;
  };
}
/** A CRM company as the warehouse knows it: its website (entities.key), name, and its ids at the CRM. */
export type CrmCompany = { key?: string | null; name?: string | null; ids?: string[] | null };
/** Index the target accounts once; `match` finds a CRM company's account: CRM id, then website, then normalized name. */
export function accountMatcher(accounts: MatchAccount[]) {
  const byId = new Map<string, string>(), byHost = new Map<string, string>(), byName = new Map<string, string | null>();
  for (const a of accounts) {
    // Source-qualified, as the warehouse links them (wh.identity source:external_id): HubSpot companies, Zoho accounts.
    if (a.crmId) byId.set(`hubspot:company:${a.crmId}`, a.id);
    if (a.zohoId) byId.set(`zoho_crm:account:${a.zohoId}`, a.id);
    const h = hostOf(a.domain); if (h) byHost.set(h, a.id);
    const n = normName(a.name); if (n.length >= 2) byName.set(n, byName.has(n) && byName.get(n) !== a.id ? null : a.id);   // two accounts, one name: no match
  }
  return (c: CrmCompany): { id: string; by: "id" | "website" | "name" } | null => {
    // Older rows / tests may carry the id without its source: a bare "company:<id>" is HubSpot's.
    for (const x of c.ids ?? []) { const k = /^(hubspot|zoho_crm|salesforce|pipedrive):/.test(String(x)) ? String(x) : `hubspot:${x}`; const id = byId.get(k); if (id) return { id, by: "id" }; }
    const h = hostOf(c.key); if (h && byHost.has(h)) return { id: byHost.get(h)!, by: "website" };
    const n = normName(c.name); const id = n.length >= 2 ? byName.get(n) : undefined;
    return id ? { id, by: "name" } : null;
  };
}

// ---- read to ----------------------------------------------------------------------------------------------------------------
type Sec = { id: string; kind: string; f?: Record<string, string | undefined> };
/** Plain names where the kind label reads like builder talk (the canvas editor's Sections list words). */
const PLAIN: Partial<Record<Kind, string>> = { nav: "Top bar", hero: "Top of the page", logos: "Customer logos", case: "Customer story", asset: "Ebook and form", cta: "Final button", quote: "Testimonials", form: "Form" };
/** The section's own title when it's short and plain ("What's inside", "Book a time"), else a plain name for its kind. */
export function sectionLabel(s: Sec | undefined): string {
  if (!s) return "";
  const t = String(s.f?.title ?? "").replace(/\{\{[^}]*\}\}/g, "").replace(/<[^>]*>|[*_=~]{1,2}/g, "").replace(/\s+/g, " ").trim();
  // Not the top, the bar or the ebook block (its title is the ebook's: "Read to: The Playbook" would say they read it).
  if (t && t.length <= 32 && !["hero", "nav", "asset"].includes(s.kind)) return t;
  return PLAIN[s.kind as Kind] ?? KIND_LABEL[s.kind as Kind] ?? s.kind;
}
/** The furthest of the reached section ids (in the page's order), and how many distinct sections were seen. */
export function readTo(sections: Sec[], reaches: (string | null)[], seens: (string[] | null)[]): { readTo?: string; readToId?: string; seen?: number; sections: number } {
  const order = new Map(sections.map((s, i) => [s.id, i]));
  let far = -1;
  for (const r of [...reaches, ...seens.flatMap((x) => x ?? [])]) { const i = r ? order.get(r) : undefined; if (i != null && i > far) far = i; }
  const seen = new Set(seens.flatMap((x) => x ?? []).filter((x) => order.has(x)));
  if (far < 0) return { sections: sections.length };
  return { readTo: sectionLabel(sections[far]), readToId: sections[far]!.id, seen: Math.max(seen.size, 1), sections: sections.length };
}
