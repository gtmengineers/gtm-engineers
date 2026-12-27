// Only demo mode loads this file in the browser (lib/demo-lazy.ts); the real helpers live in lib/abm-kit.ts.
// ABM demo data. ABM keeps no company list of its own: the demo reads Outbound's company and person records (the demo
// workspace's, from /api/abm/demo) and lays the ABM story over them: which records are targets (tier, owner), their
// signals, the drafts and tasks, page versions and campaigns. `pickSlots` decides which record plays which part,
// deterministically, so the server (which adds the buying-committee people as Outbound person records) and the browser
// agree. Every company and person here is invented; emails are on the reserved ".example" domain. Dates are relative to
// today so the demo always looks current. No "use client": the server imports pickSlots and committeeFor.
import type { AbmState, Account, Campaign, Draft, PageVersion, Person, Play, Role, Run, Signal, SignalKind, Task, Visitor, Program } from "./abm";
import { buildPlan, touchDate } from "./abm-program";
import { DAY, industryOf, OWNERS, ROLES, roleFromTitle } from "./abm-kit";
import { uid } from "./uid";
const ago = (days: number, hours = 0) => new Date(Date.now() - days * DAY - hours * 36e5).toISOString();

const TITLES: Record<Role, string[]> = {
  Champion: ["Head of Operations", "Operations Manager", "Revenue Operations Manager"],
  "Economic buyer": ["COO", "CFO", "VP Operations"],
  Technical: ["IT Manager", "Head of IT", "Systems Lead"],
  "Legal / procurement": ["Legal Operations Lead", "General Counsel", "Procurement Manager"],
  User: ["Contract Manager", "Office Manager", "Procurement Specialist"],
};
const FIRST = ["Ana", "Marcus", "Hannah", "Leo", "Paige", "Noah", "Elena", "Ryan", "Maya", "Sam", "Ivy", "Tomas", "Grace", "Omar", "Lena", "Felix", "Nadia", "Jonah", "Clara", "Theo"];
const LAST = ["P.", "T.", "K.", "D.", "S.", "R.", "M.", "B.", "C.", "L.", "W.", "F."];

/** Fernway's own customers, by industry: the logo strip on a personalized page shows the same industry's. */
export const CUSTOMERS: { name: string; industry: string }[] = [
  { name: "Brightline", industry: "Logistics" }, { name: "Alder Freight", industry: "Logistics" },
  { name: "Corvo", industry: "Professional services" }, { name: "Mosaic Advisors", industry: "Financial services" },
  { name: "Kestrel Clinics", industry: "Healthcare" }, { name: "Pebble Health", industry: "Healthcare" },
  { name: "Clover Systems", industry: "Software" }, { name: "Quarry Tools", industry: "Manufacturing" },
];

export function h(s: string) { let x = 2166136261; for (let i = 0; i < s.length; i++) { x ^= s.charCodeAt(i); x = Math.imul(x, 16777619); } return x >>> 0; }

// ---- which Outbound record plays which part ---------------------------------------------------------------------------
/** An Outbound company record as ABM's demo reads it. */
export type CompanyRec = { id: string; name: string; domain: string; employees: number | null; country: string | null; industry?: string | null; customer?: boolean; dnc?: boolean; list?: string | null; fit?: string | null; fitScore?: number | null; about?: string | null; hiring?: string | null };
/** An Outbound person record. `role` is the committee role ABM gave them (attr `abm_role`), if any. */
export type PersonRec = { id: string; name: string; title: string; email: string; domain: string; role?: Role | null; emailStatus?: string | null; dnc?: boolean; left?: boolean; customer?: boolean };

export type Slot = [key: string, source: Account["source"], tier: 0 | 1 | 2 | 3, owner: number, heat: 0 | 1 | 2 | 3, why?: string];
// 24 targets (8 / 10 / 6), 16 suggestions; s1–s9 and s13 carry this week's story.
const SLOTS: Slot[] = [
  ["s1", "fit", 1, 0, 3], ["s2", "closed-lost", 1, 1, 2, "Lost in June: no owner for the rollout"], ["s3", "fit", 1, 0, 2], ["s4", "open-deal", 1, 2, 2],
  ["s5", "net-new", 1, 1, 1, "Hiring a Legal Operations Lead"], ["s6", "closed-lost", 1, 2, 1, "Lost in April: chose spreadsheets"], ["s7", "fit", 1, 0, 0], ["s8", "fit", 1, 1, 2],
  ["s9", "fit", 2, 2, 3], ["s10", "fit", 2, 0, 1], ["s11", "net-new", 2, 1, 0, "Raised a Series A"], ["s12", "fit", 2, 2, 1], ["s13", "closed-lost", 2, 0, 3, "Lost in March: timing"],
  ["s14", "fit", 2, 1, 0], ["s15", "net-new", 2, 2, 1, "Hiring a Contract Manager"], ["s16", "fit", 2, 0, 0], ["s17", "fit", 2, 1, 1], ["s18", "net-new", 2, 2, 0, "New Head of Operations"],
  ["s19", "fit", 3, 0, 0], ["s20", "fit", 3, 1, 1], ["s21", "net-new", 3, 2, 0], ["s22", "fit", 3, 0, 0], ["s23", "fit", 3, 1, 1], ["s24", "net-new", 3, 2, 0],
  ["s25", "fit", 0, 0, 1], ["s26", "fit", 0, 1, 2], ["s27", "closed-lost", 0, 2, 1, "Lost in May: price"], ["s28", "closed-lost", 0, 0, 0, "Lost in February: went with a bigger suite"],
  ["s29", "open-deal", 0, 1, 1], ["s30", "net-new", 0, 2, 1, "Raised a seed round"], ["s31", "net-new", 0, 0, 0, "Hiring a Head of Operations"], ["s32", "fit", 0, 1, 0],
  ["s33", "fit", 0, 2, 1], ["s34", "closed-lost", 0, 0, 0, "Lost in August: no budget"], ["s35", "net-new", 0, 1, 1, "New CFO"], ["s36", "fit", 0, 2, 0],
  ["s37", "fit", 0, 0, 2], ["s38", "net-new", 0, 1, 0, "Hiring a Contract Manager"], ["s39", "fit", 0, 2, 0], ["s40", "closed-lost", 0, 0, 0, "Lost in July: timing"],
];
const WHY: Record<Account["source"], string> = { fit: "Fits your ICP", "closed-lost": "Closed-lost", "open-deal": "Sales is working it", "net-new": "New to you", customer: "Customer", competitor: "Competitor" };

/** The record for each slot: the target list first, then best fit; customers and do-not-contact never become targets. */
export function pickSlots(companies: CompanyRec[]): { slot: Slot; rec: CompanyRec }[] {
  const ok = companies.filter((c) => !c.customer && !c.dnc && c.fit !== "drop" && (c.employees ?? 50) >= 15);
  const ranked = [...ok].sort((a, b) => Number(b.list === "target") - Number(a.list === "target") || (b.fitScore ?? 0) - (a.fitScore ?? 0) || h(a.domain) - h(b.domain));
  return SLOTS.slice(0, ranked.length).map((slot, i) => ({ slot, rec: ranked[i]! }));
}

/** The buying committee ABM adds for a slot (as Outbound person records): tier 1 most roles, tier 2 some, tier 3 a few. */
export function committeeFor(slot: Slot, rec: CompanyRec): { name: string; title: string; email: string; role: Role; emailStatus: string; left?: boolean }[] {
  const [key, , tier, , heat] = slot; const x = h(rec.domain);
  const fixed: Record<string, Role[]> = {
    s1: ["Champion", "Economic buyer", "Technical", "User"], s2: ["Economic buyer", "User"], s3: ["Champion", "Economic buyer", "Technical", "Legal / procurement", "User"],
    s9: ["Champion", "User"], s13: ["Economic buyer", "Champion"],
  };
  const n = tier === 1 ? 3 + (x % 3) : tier === 2 ? 2 + (x % 3) : tier === 3 ? 1 + (x % 3) : heat > 1 ? 2 : 1;
  const roles = fixed[key] ?? ROLES.filter((_, i) => (i + x) % 5 < n);
  const base = rec.domain.replace(/\.[a-z.]+$/, "");
  const used = new Set<string>();
  const out: { name: string; title: string; email: string; role: Role; emailStatus: string; left?: boolean }[] = roles.map((role, i) => {
    let k = (x >>> (i * 3)) + i * 7; let f = FIRST[k % FIRST.length]!;
    while (used.has(f)) { k++; f = FIRST[k % FIRST.length]!; }
    used.add(f);
    const l = LAST[(k >>> 2) % LAST.length]!;
    return { name: `${f} ${l}`, title: TITLES[role][(x + i) % 3]!, email: `${f.toLowerCase()}.${l[0]!.toLowerCase()}@${base}.example`, role, emailStatus: (x + i) % 7 === 3 ? "risky" : "verified" };
  });
  // s2: a past champion at a customer just started there (the champion play's story).
  if (key === "s2") out.push({ name: "Sam R.", title: "Head of Operations", email: `sam.r@${base}.example`, role: "Champion", emailStatus: "verified" });
  // s8: the economic buyer left the company (the "left the company" alert).
  if (key === "s8") out.push({ name: "Jonah W.", title: "VP Operations", email: `jonah.w@${base}.example`, role: "Economic buyer", emailStatus: "verified", left: true });
  return out;
}

// ---- the story over those records ----------------------------------------------------------------------------------
const PAGES = ["/pricing", "/demo", "/templates", "/blog/renewal-calendar", "/customers", "/integrations", "/security", "/blog/notice-periods"];
const HIGH = new Set(["/pricing", "/demo"]);
function genSignals(a: Account, people: Person[], heat: number): Signal[] {
  const x = h(a.domain + "s"); const out: Signal[] = [];
  const count = heat === 0 ? x % 2 : heat === 1 ? 2 : 4;
  for (let i = 0; i < count; i++) {
    const y = h(a.domain + i);
    const days = heat >= 2 && i === 0 ? 1 + (y % 6) : 10 + (y % 70);
    const kind = (["visit", "visit", "visit", "ad", "hiring", "email"] as SignalKind[])[y % 6]!;
    const p = people[y % Math.max(1, people.length)];
    if (kind === "visit") { const page = PAGES[(y >>> 3) % PAGES.length]!; out.push({ id: uid(), accountId: a.id, personId: p?.id, kind, page, high: HIGH.has(page), text: `${p ? p.name : "Someone"} visited ${page}`, at: ago(days, y % 9) }); }
    else if (kind === "ad") out.push({ id: uid(), accountId: a.id, personId: p?.id, kind, text: `${p?.name ?? "Someone"} clicked your LinkedIn ad`, at: ago(days, 2) });
    else if (kind === "hiring") out.push({ id: uid(), accountId: a.id, kind, text: `Hiring a ${["Contract Manager", "Legal Operations Lead", "Head of Operations"][y % 3]}`, at: ago(days) });
    else out.push({ id: uid(), accountId: a.id, personId: p?.id, kind, text: `${p?.name ?? "Someone"} opened and clicked your email`, at: ago(days, 4) });
  }
  return out;
}
const S = (accountId: string, kind: SignalKind, text: string, days: number, o: Partial<Signal> = {}): Signal => ({ id: uid(), accountId, kind, text, at: ago(days, 3), ...o });

export const personFromRec = (r: PersonRec, accountId: string): Person => ({
  id: r.id, accountId, name: r.name, title: r.title, role: r.role ?? roleFromTitle(r.title), email: r.email, emailStatus: r.emailStatus ?? undefined,
  ...(r.dnc ? { dnc: true } : {}), ...(r.left ? { left: true } : {}),
});
export const accountFromRec = (c: CompanyRec, o: Partial<Account> = {}): Account => ({
  id: c.id, name: c.name, domain: c.domain, industry: industryOf(c.name, c.industry), employees: c.employees ?? 40 + (h(c.domain) % 150), country: c.country ?? "United States",
  source: c.customer ? "customer" : "fit", fit: Math.round((c.fitScore ?? 0.7) * 100), why: c.customer ? "Customer" : c.list === "target" ? "On your target list" : WHY.fit, owner: OWNERS[h(c.domain) % 3]!, lastActivity: "", ...o,
});

/** The demo over Outbound's records. With no records (Outbound not set up) it's empty and ABM says so. */
export function demoAbm(companies: CompanyRec[], peopleRecs: PersonRec[]): Omit<AbmState, "jobs" | "seed"> {
  const accounts: Account[] = []; const people: Person[] = []; let signals: Signal[] = [];
  const keyOf = new Map<string, string>(); // slot key → account id
  for (const { slot, rec } of pickSlots(companies)) {
    const [key, source, tier, owner, heat, why] = slot;
    const a = accountFromRec(rec, { source, why: why ?? WHY[source], owner: OWNERS[owner]!, ...(tier ? { tier, pickedAt: ago(30 + (h(rec.id) % 20)) } : {}) });
    accounts.push(a); keyOf.set(key, a.id);
    const ps = peopleRecs.filter((p) => p.domain === rec.domain).map((p) => personFromRec(p, a.id));
    people.push(...ps);
    if (!["s1", "s2", "s3", "s4", "s9", "s13", "s5"].includes(key)) signals.push(...genSignals(a, ps, heat));
  }
  // Two customers show as left out (never targets).
  for (const c of companies.filter((x) => x.customer).slice(0, 2)) accounts.push(accountFromRec(c, { source: "customer", why: "Customer" }));
  const A = (k: string) => keyOf.get(k) ?? "";
  const P = (k: string, r: Role) => people.find((p) => p.accountId === A(k) && p.role === r && !p.left) ?? people.find((p) => p.accountId === A(k) && !p.left);
  const nm = (p?: Person) => p?.name ?? "Someone";
  // This week's story: s1 on pricing; s2's new Head of Operations was a champion at a customer; s3 on the ads; s4 opened a
  // deal; s9 with three people; s13 warm. s8's economic buyer left, and someone there replied.
  if (A("s1")) {
    const ch = P("s1", "Champion"), eb = P("s1", "Economic buyer"), us = P("s1", "User");
    signals.push(S(A("s1"), "visit", `${nm(ch)} visited /pricing`, 1, { personId: ch?.id, page: "/pricing", high: true }), S(A("s1"), "visit", `${nm(eb)} visited /pricing`, 2, { personId: eb?.id, page: "/pricing", high: true }),
      S(A("s1"), "ad", `${nm(ch)} clicked your Thought Leader ad`, 3, { personId: ch?.id }), S(A("s1"), "visit", `${nm(us)} visited /templates`, 5, { personId: us?.id, page: "/templates" }),
      S(A("s1"), "visit", "Someone visited /blog/renewal-calendar", 20, { page: "/blog/renewal-calendar" }));
  }
  const sam = people.find((p) => p.accountId === A("s2") && p.name === "Sam R.");
  if (sam) { sam.pastChampion = "Brightline"; signals.push(S(A("s2"), "job", "Sam R. started as Head of Operations · your champion at Brightline", 2, { personId: sam.id }), S(A("s2"), "visit", "Someone visited /customers", 3, { page: "/customers" }), S(A("s2"), "visit", "Someone visited /pricing", 41, { page: "/pricing", high: true })); }
  if (A("s3")) {
    const eb = P("s3", "Economic buyer"), ch = P("s3", "Champion"), us = P("s3", "User");
    signals.push(S(A("s3"), "ad", `${nm(eb)} clicked your LinkedIn ad`, 2, { personId: eb?.id }), S(A("s3"), "ad", `${nm(ch)} clicked your LinkedIn ad`, 3, { personId: ch?.id }), S(A("s3"), "ad", `${nm(us)} liked your Thought Leader ad`, 4, { personId: us?.id }),
      S(A("s3"), "visit", `${nm(ch)} visited /integrations`, 4, { personId: ch?.id, page: "/integrations" }), S(A("s3"), "form", `${nm(us)} signed up for the renewals webinar`, 12, { personId: us?.id }));
  }
  if (A("s4")) { const eb = P("s4", "Economic buyer"); signals.push(S(A("s4"), "form", `${nm(eb)} booked a demo`, 5, { personId: eb?.id }), S(A("s4"), "visit", `${nm(eb)} visited /pricing`, 6, { personId: eb?.id, page: "/pricing", high: true }), S(A("s4"), "visit", "Someone visited /security", 16, { page: "/security" })); }
  if (A("s5")) signals.push(S(A("s5"), "hiring", "Hiring a Legal Operations Lead", 6), S(A("s5"), "funding", "Raised a $14M Series B", 9));
  if (A("s9")) { const ch = P("s9", "Champion"), us = P("s9", "User"); signals.push(S(A("s9"), "visit", `${nm(ch)} visited /pricing`, 1, { personId: ch?.id, page: "/pricing", high: true }), S(A("s9"), "visit", `${nm(us)} visited /integrations`, 2, { personId: us?.id, page: "/integrations" }), S(A("s9"), "visit", "Someone else visited /security", 3, { page: "/security" }), S(A("s9"), "email", `${nm(ch)} opened and clicked your email`, 18, { personId: ch?.id })); }
  if (A("s13")) { const ch = P("s13", "Champion"); signals.push(S(A("s13"), "visit", "Someone visited /pricing", 3, { page: "/pricing", high: true }), S(A("s13"), "visit", "Someone visited /demo", 3, { page: "/demo", high: true }), S(A("s13"), "visit", `${nm(ch)} visited /customers`, 6, { personId: ch?.id, page: "/customers" })); }
  const byId = (id: string) => accounts.find((a) => a.id === id);
  const left = people.find((p) => p.accountId === A("s8") && p.left);
  if (left) signals.push(S(A("s8"), "job", `${left.name} left ${byId(A("s8"))?.name} · was your economic buyer`, 4, { personId: left.id }));
  const th = people.find((p) => p.accountId === A("s8") && !p.left);
  if (th) { th.replied = ago(8); signals.push(S(A("s8"), "email", `${th.name} replied to your email`, 8, { personId: th.id })); }
  signals = signals.sort((x, y) => y.at.localeCompare(x.at));
  for (const a of accounts) a.lastActivity = signals.find((s) => s.accountId === a.id)?.at ?? a.pickedAt ?? ago(60);
  if (A("s4")) byId(A("s4"))!.openDeal = { amount: 24000, stage: "Proposal", since: ago(4) };
  if (A("s29")) byId(A("s29"))!.openDeal = { amount: 12000, stage: "Discovery", since: ago(20) };
  for (const a of accounts) a.researchAt = ago(0, 2 + (h(a.id) % 30));

  const plays: Play[] = [
    { id: "pl1", kind: "pricing", on: true, name: "Tier 1 visits pricing", trigger: "A tier 1 account visits pricing or demo", audience: "Tier 1", persona: "Champion, else Economic buyer", action: "Alert the owner · draft an email with a case study" },
    { id: "pl2", kind: "champion", on: true, name: "Champion changed jobs", trigger: "A past champion starts at a new company", audience: "Any company that fits your ICP", persona: "That person", action: "Draft a personal note" },
    { id: "pl3", kind: "multi", on: true, name: "2+ people this week", trigger: "2 or more people from one account visit in a week", audience: "Tiers 1–2", persona: "Everyone who visited, by role", action: "Draft one email per person (multi-thread)" },
    { id: "pl4", kind: "ads", on: true, name: "Engaged with ads", trigger: "An account has 3+ ad events in a week", audience: "Tiers 1–3", persona: "Economic buyer and Champion", action: "Connect on LinkedIn task for the owner" },
  ];
  const drafts: Draft[] = []; const tasks: Task[] = []; const runs: Run[] = [];
  const d = (id: string, playId: string, person: Person | undefined, kind: Draft["kind"], days: number, extra: Partial<Draft> = {}) => {
    if (!person) return; const a = byId(person.accountId)!;
    drafts.push({ id, playId, accountId: a.id, personId: person.id, kind, state: "review", createdAt: ago(days), ...draftText(kind, a, person), ...extra });
  };
  d("d1", "pl1", P("s1", "Champion"), "pricing", 1);
  d("d2", "pl2", sam, "champion", 2);
  d("d3", "pl3", P("s9", "Champion"), "multi", 1);
  d("d4", "pl3", P("s9", "User"), "multi", 1);
  d("d5", "pl1", th, "pricing", 9, { state: "sent", sentAt: ago(9) });
  const s3eb = P("s3", "Economic buyer"), s3ch = P("s3", "Champion");
  if (s3eb) tasks.push({ id: "t1", playId: "pl4", accountId: A("s3"), personId: s3eb.id, kind: "connect", text: `Connect on LinkedIn with ${s3eb.name}`, createdAt: ago(2) });
  if (s3ch && s3ch !== s3eb) tasks.push({ id: "t2", playId: "pl4", accountId: A("s3"), personId: s3ch.id, kind: "connect", text: `Connect on LinkedIn with ${s3ch.name}`, createdAt: ago(2) });
  const r = (playId: string, k: string, status: Run["status"], note: string, days: number, personId?: string) => { if (A(k)) runs.push({ id: uid(), playId, accountId: A(k), personId, status, note, at: ago(days, 1) }); };
  r("pl1", "s1", "drafted", `Draft to ${nm(P("s1", "Champion"))} · owner alerted (Dana O.)`, 1, P("s1", "Champion")?.id);
  r("pl3", "s9", "drafted", `Drafts to ${nm(P("s9", "Champion"))} and ${nm(P("s9", "User"))} · missing: Economic buyer, Technical, Procurement`, 1);
  if (sam) r("pl2", "s2", "drafted", "Draft to Sam R. (champion at Brightline)", 2, sam.id);
  r("pl4", "s3", "task", "2 connect tasks for Dana O.", 2);
  r("pl1", "s4", "skipped", "Open deal: Ivy K. works it", 6);
  if (th) { r("pl1", "s8", "stopped", `${th.name} replied: plays stopped for them`, 8, th.id); r("pl1", "s8", "sent", `Sent to ${th.name} from Gmail`, 9, th.id); }
  r("pl3", "s13", "skipped", "Only 1 known person this week", 3);
  runs.sort((x, y) => y.at.localeCompare(x.at));

  const pg = (id: string, scope: PageVersion["scope"], key: string, label: string, h1: string, sub: string, industry: string, state: PageVersion["state"], views: number, clicks: number): PageVersion => ({
    id, scope, key, label, h1, sub, logos: CUSTOMERS.filter((c) => c.industry === industry).map((c) => c.name).slice(0, 3), proof: "{proof}", cta: "See it with your contracts", state, views, clicks, updatedAt: ago(views ? 12 : 1) });
  const pages: PageVersion[] = [];
  const a1 = byId(A("s1")), a2 = byId(A("s2"));
  if (a1) pages.push(pg("pg1", "account", a1.id, a1.name, `${a1.name}: every contract in one place`, `Renewal dates, notice periods and owners for ${a1.employees} people, without a legal team.`, a1.industry, "live", 46, 9));
  if (a2) pages.push(pg("pg2", "account", a2.id, a2.name, `${a2.name}: vendor contracts your ops team can find`, "Every supplier contract, with reminders before anything renews.", a2.industry, "review", 0, 0));
  pages.push(pg("pg3", "industry", "Logistics", "Logistics · tier 2", "Contract management for logistics teams", "Carrier, warehouse and customer contracts with renewal reminders.", "Logistics", "live", 212, 31),
    pg("pg4", "industry", "Healthcare", "Healthcare · tier 2", "Contract management for clinics and health teams", "Supplier and payer contracts in one place, with a person named on each.", "Healthcare", "live", 158, 17),
    pg("pg5", "tier", "3", "All tier 3", "Contracts for teams without a legal department", "One place for every contract, and a reminder before each renewal.", "Software", "live", 390, 29));

  const camp = (id: string, tier: 1 | 2 | 3, ids: string[], titles: string[], seniority: string[], state: Campaign["state"], o: Partial<Campaign> = {}): Campaign => ({ id, tier, name: `Tier ${tier} · LinkedIn`, companies: ids, titles, seniority, daily: tier === 1 ? 40 : 25, cap: tier === 1 ? 1200 : 750, state, results: [], spend: 0, ...o });
  const t = (n: number) => accounts.filter((a) => a.tier === n).map((a) => a.id);
  const results: Campaign["results"] = t(1).map((id) => { const y = h(id + "ad"); const quiet = id === A("s7"); const imp = quiet ? 2 : 180 + (y % 900); const clicks = quiet ? 0 : id === A("s3") ? 9 : id === A("s1") ? 6 : y % 5; return { accountId: id, impressions: imp, clicks, engaged: clicks >= 4 }; });
  const campaigns: Campaign[] = [
    camp("c1", 1, t(1), ["Head of Operations", "COO", "General Counsel", "Legal Operations Lead"], ["Director", "VP", "CXO"], "live", { creative: { kind: "tla", postId: "founder-1", label: "Founder's post: “The contracts that renewed without anyone deciding”" }, launchedAt: ago(18), results, spend: 686 }),
    camp("c2", 2, t(2), ["Operations Manager", "Finance Director", "Legal Operations Lead"], ["Director"], "draft", { creative: { kind: "tla", postId: "founder-2", label: "Founder's post: “The 4 days between 'looks good' and signed”" } }),
    camp("c3", 3, t(3), [], [], "draft"),
  ];

  const visitors: Visitor[] = [
    { id: "v1", name: "Granite Freight", domain: "granitefreight.com", industry: "Logistics", employees: 95, confidence: 91, pages: ["/pricing", "/templates"], visits: 4, lastSeen: ago(0, 3) },
    { id: "v2", name: "Orchid Dental Group", domain: "orchiddental.com", industry: "Healthcare", employees: 140, confidence: 74, pages: ["/blog/notice-periods"], visits: 2, lastSeen: ago(1, 5) },
    { id: "v3", name: "Bluefin Advisory", domain: "bluefinadvisory.com", industry: "Financial services", employees: 38, confidence: 58, pages: ["/customers", "/security"], visits: 2, lastSeen: ago(4) },
  ];

  // One 1:1 program already running (week 3 of 8) on s3, so the ABM section has one in flight.
  const programs: Program[] = [];
  const pa = byId(A("s3"));
  if (pa) {
    const ps = people.filter((p) => p.accountId === pa.id);
    const start = ago(15);
    const plan = buildPlan("tier1", { name: pa.name, industry: pa.industry, employees: pa.employees, tier: 1, signals: signals.filter((s) => s.accountId === pa.id).map((s) => s.text) }, ps.map((p) => ({ id: p.id, name: p.name, role: p.role, title: p.title })), pa.owner, "contract management");
    programs.push({
      id: "pr1", accountId: pa.id, template: "tier1", state: "approved", goal: plan.goal, pain: plan.pain, exit: plan.exit, weeks: plan.weeks, owner: pa.owner, startAt: start, createdAt: ago(16), approvedAt: start,
      touches: plan.touches.map((x, i) => { const due = touchDate(start, x.week, x.day); const past = new Date(due).getTime() < Date.now(); return { id: `pr1t${i}`, ...x, due, status: past ? (x.channel === "email" || x.channel === "case-study" || x.channel === "invite" ? "sent" : "done") : "planned" }; }),
    });
  }

  return {
    accounts, people, signals, plays, runs, drafts, tasks, pages, campaigns, visitors, programs, assets: [],
    tag: { siteKey: "abm_fw_3f9c2a", seenAt: ago(0, 2), site: "fernway.io", provider: { name: "Snitcher", via: "api", at: ago(26) } },
    settings: {
      tier1Max: 30, listMin: 20, listMax: 50, weeklyCap: 3, reentryDays: 30, threshold: 40,
      weights: { highIntent: 20, visit: 4, form: 30, ad: 8, email: 25, hiring: 10, funding: 12, job: 25 },
      owners: OWNERS, guard: { customers: true, openDeals: true, competitors: true }, consentElsewhere: "on",
      linkedin: { account: "Fernway · ad account", at: ago(40) }, pageUrl: "fernway.io",
      columns: ["tier", "stage", "score", "signal", "committee", "owner", "deal", "activity"],
    },
  };
}

/** Founder posts that can run as a Thought Leader Ad when the LinkedIn agent has none posted yet. */
export const FOUNDER_POSTS = [
  { id: "founder-1", text: "The contracts that renewed without anyone deciding", reactions: 412 },
  { id: "founder-2", text: "The 4 days between 'looks good' and signed", reactions: 268 },
  { id: "founder-3", text: "What we learned reading 2,000 notice periods", reactions: 190 },
];

/** Report numbers that need a CRM (meetings, pipeline, win rate, velocity, spend): demo values, target vs non-target. */
export const REPORT = { meetings: [9, 4], pipeline: [186000, 74000], winRate: [31, 18], velocity: [41, 63], spendPerOpp: 820 };

// ---- the customer's Claude, demo stand-in: what it writes ------------------------------------------------------------
/** The text a draft starts with. `{proof}` is swapped for a real customer result from the Brain when shown; with none, the
 *  placeholder shows and Approve stays off. */
export function draftText(kind: Draft["kind"], a: Account, p: Person, brief?: string): { subject: string; body: string } {
  const first = p.name.split(" ")[0];
  const owner = a.owner.split(" ")[0];
  if (kind === "champion") return {
    subject: `Congrats on ${a.name}`,
    body: `Hi ${first},\n\nCongrats on the new role at ${a.name}. It was good working with you at ${p.pastChampion ?? "your last company"}.\n\nIf contracts end up on your list again, I'm happy to set Fernway up the way you had it, with the renewal calendar from day one.\n\n${owner}`,
  };
  if (kind === "program") return {
    subject: p.role === "Economic buyer" ? `What missed renewals cost ${a.name}` : p.role === "Technical" ? `${a.name}, contracts and your security review` : p.role === "Legal / procurement" ? "How contract reviews usually go" : `${a.name}'s contracts, one owner each`,
    body: `Hi ${first},\n\n${a.industry} teams around ${a.employees} people usually come to us when a renewal slips past its notice date. {proof}\n\n${brief && /case study/i.test(brief) ? "I wrote up the closest one for you." : `Worth 20 minutes to see it on ${a.name}'s own contracts?`}\n\n${owner}`,
  };
  if (kind === "multi") return {
    subject: p.role === "User" ? `Finding a contract in under a minute at ${a.name}` : `${a.name}'s contracts, one owner each`,
    body: p.role === "User"
      ? `Hi ${first},\n\nMost ${a.industry.toLowerCase()} teams we work with start because nobody can find the signed version. {proof}\n\nWould a 15-minute look at the templates help?\n\n${owner}`
      : `Hi ${first},\n\nA few people at ${a.name} have been looking at how teams handle renewals. {proof}\n\nWorth comparing notes for 20 minutes?\n\n${owner}`,
  };
  return {
    subject: `${a.name} and renewal dates`,
    body: `Hi ${first},\n\n${a.industry} teams your size usually come to us when a renewal slips past its notice date. {proof}\n\nWould 20 minutes next week to map it to ${a.name} be useful?\n\n${owner}`,
  };
}

/** Demo control "Signals come in": a pricing visit on a quiet tier 1, two people at a tier 2, a demo visit on the hottest. */
export const NEW_SIGNALS = (accounts: Account[], people: Person[]): Signal[] => {
  const t1 = accounts.filter((a) => a.tier === 1); const t2 = accounts.filter((a) => a.tier === 2);
  const out: Signal[] = []; const now = new Date().toISOString();
  const quiet = t1[5] ?? t1.at(-1); const two = t2[3] ?? t2[0]; const hot = t1[0];
  const P = (aid?: string, i = 0) => people.filter((p) => p.accountId === aid && !p.left)[i];
  if (quiet) { const e = P(quiet.id); out.push({ id: uid(), accountId: quiet.id, personId: e?.id, kind: "visit", page: "/pricing", high: true, text: `${e?.name ?? "Someone"} visited /pricing`, at: now }); }
  if (two) { const p1 = P(two.id), p2 = P(two.id, 1); out.push({ id: uid(), accountId: two.id, personId: p1?.id, kind: "visit", page: "/templates", text: `${p1?.name ?? "Someone"} visited /templates`, at: now }, { id: uid(), accountId: two.id, personId: p2?.id, kind: "visit", page: "/pricing", high: true, text: `${p2?.name ?? "Someone"} visited /pricing`, at: now }); }
  if (hot) { const c = people.find((p) => p.accountId === hot.id && p.role === "Economic buyer" && !p.left); out.push({ id: uid(), accountId: hot.id, personId: c?.id, kind: "visit", page: "/demo", high: true, text: `${c?.name ?? "Someone"} visited /demo`, at: now }); }
  return out;
};
