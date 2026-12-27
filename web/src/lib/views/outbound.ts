// Outbound's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the
// pattern). Moved from lib/data/demo/outbound.ts unchanged: the demo passes the fixtures (components/agent-outbound/
// data.ts), the server passes the company's warehouse records of the same names (pipeline/views/areas.ts).
import type * as ObData from "@/components/agent-outbound/data";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { CellIn, TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { CampaignRow, Lead, ListSource, PlanSource, PlayStep } from "@/contracts/outbound";
import type { ListQuery, Params, TablePage } from "@/contracts/shape";
import type { AreaDef, Toolkit } from "./toolkit";

export type OutboundFixtures = Pick<typeof ObData, "ACCOUNTS" | "DOMAINS" | "DRAFTS" | "ICPS" | "LEADS" | "LISTS" | "MAILBOXES" | "MEETINGS" | "MORE_START" | "MY_PLAYS" | "OB_FLOWS" | "OB_WORK" | "OPS" | "RECIPES" | "REPLIES" | "RESULTS" | "SAVED" | "START_CARDS" | "TEMPLATES" | "WATERFALL"> & { OUTBOUND_PROFILE: ProfileSpec; /** The last Find leads run (the outbound.find job); the demo shows its own leads. */ FOUND?: import("@/contracts/outbound").Lead[]; /** Only the demo passes it: its fixed starting plan (Carriers Q1). A real company starts blank, campaigns or not. */ DEMO_PLAN?: boolean; CAMPAIGN_PLAN_SAVED?: { name: string; steps: import("@/components/agent-ui/kit/patterns/recipe").RecipeStep[]; versions: { id: string; label: string; when: string; by: string }[] } };

export function buildOutbound(F: OutboundFixtures, { page, pageOf }: Toolkit): AreaDef {
  const { ACCOUNTS, DOMAINS, DRAFTS, ICPS, LEADS, LISTS, MAILBOXES, MEETINGS, MORE_START, MY_PLAYS, OB_FLOWS, OB_WORK, OPS, RECIPES, REPLIES, RESULTS, SAVED, START_CARDS, TEMPLATES, WATERFALL, OUTBOUND_PROFILE } = F;
/* ------------------------------------------------------------------ the list table (cells in each demo state) */

type GridMode = "normal" | "running" | "held" | "ai" | "errors" | "notrun" | "empty";
const LIST_COLS: TCol[] = [
  { id: "company", label: "Company", kind: "text", width: 190, frozen: true },
  { id: "person", label: "Person", kind: "person", width: 170 },
  { id: "title", label: "Title", kind: "text", width: 210 },
  { id: "email", label: "Work email", kind: "email", width: 240, from: "Waterfall · 6 tools", price: "$0.03", tools: WATERFALL.map((w) => ({ tool: w.tool, found: w.found, price: w.price })) },
  { id: "fit", label: "Fit", kind: "score", width: 110, from: "Score against your ICP", price: "$0.0005" },
  { id: "employees", label: "Employees", kind: "number", width: 110, num: true },
  { id: "tech", label: "Tech stack", kind: "data", width: 220, from: "BuiltWith", price: "$0.04", tools: [{ tool: "BuiltWith", found: 371 }] },
  { id: "research", label: "In-house legal?", kind: "research", width: 180, from: "Web research", price: "$0.006" },
  { id: "line", label: "First line", kind: "ai", width: 320, from: "Your AI", inputs: ["person", "title", "research"], onlyIf: "Fit is Keep" },
  { id: "instantly", label: "Instantly", kind: "send", width: 140, from: "Instantly (your key)", dest: { name: "Instantly", state: "key" }, inputs: ["email", "line"], onlyIf: "Work email is Verified" },
  { id: "hubspot", label: "HubSpot", kind: "send", width: 140, from: "HubSpot", dest: { name: "HubSpot", state: "soon" } },
];
const LIST_SOURCES: ListSource[] = [
  { name: "LinkedIn post engagers · redlines post", when: "Daily 8:00", on: true },
  { name: "Companies hiring · Legal Operations Manager", when: "Mondays 8:00", on: true },
  { name: "Google Maps · freight companies in 10 cities", when: "Every 30 days", on: false },
];
function cells(l: Lead, i: number, mode: GridMode): Record<string, CellIn> {
  const email: CellIn = mode === "running" && i >= 5 ? { state: i >= 9 ? "queued" : "finding" } : mode === "held" && i >= 8 ? { state: "hold" }
    : l.emailState === "verified" ? { v: l.email, by: l.emailFrom, cost: "$0.0005", ...(i === 0 ? { history: [{ v: "anika.rao@brightwellhealth.com", at: "Nov 28", by: "Findymail" }] } : {}) }
    : l.emailState === "risky" ? { v: l.email, state: "risky", by: "MillionVerifier: catch-all domain", cost: "$0.002" } : { state: "none", by: "Every tool in the order", cost: "Not charged" };
  const tech: CellIn = mode === "notrun" ? { state: "notrun" } : mode === "errors" && i % 7 === 2 ? { state: "error", error: "BuiltWith: timeout after 30 s", cost: "Not charged" } : mode === "held" && i >= 8 ? { state: "hold" } : mode === "running" && i >= 7 ? { state: "queued" }
    : l.techState === "none" ? { state: "none", by: "BuiltWith" } : { v: l.tech, by: "BuiltWith", cost: "$0.04", ...(i === 0 ? { fields: [["CRM", "Salesforce"], ["Contracts", "Ironclad"], ["Chat", "Slack"], ["Signed up", "2021"]] as [string, string][] } : {}) };
  const line: CellIn = mode === "ai" ? { state: "ai" } : mode === "held" && i >= 8 ? { state: "hold" } : mode === "running" && i >= 4 ? { state: "finding" }
    : { v: l.firstLine, by: "Your AI", ...(i === 2 ? { comments: [{ who: "Jordan", text: "Is this the right angle for Ardent? @Sarah", at: "Dec 5" }] } : {}), ...(i === 1 ? { locked: true } : {}) };
  return {
    company: l.company, person: l.name, title: l.title, email, fit: { v: l.fit, by: "Judge", cost: "$0.0005" }, employees: l.employees.toLocaleString("en-US"), tech,
    research: i % 4 === 3 ? { state: "notrun" } : { v: i === 4 ? "No · 2 sources · medium" : "Yes · 2 sources · high", by: "Web research", cost: "$0.006", fields: [["Source 1", `${l.domain}/about/leadership`], ["Source 2", "linkedin.com/company"], ["Confidence", i === 4 ? "Medium" : "High"]] },
    line, instantly: i < 6 ? { v: "Sent · paused campaign", by: "Instantly" } : { state: "notrun" }, hubspot: { state: "queued", by: "Waits until HubSpot is connected (coming soon)" },
  };
}
function leadRows(mode: GridMode): TRow[] {
  if (mode === "empty") return [];
  const r = LEADS.map((l, i) => ({ id: l.id, cells: cells(l, i, mode) }));
  // The same person came in twice (a webinar import): Remove duplicates shows it in its preview.
  return r[0] ? [...r.slice(0, 6), { id: "p1-again", cells: { ...r[0].cells, company: "Brightwell Health Inc.", line: { state: "notrun" } } }, ...r.slice(6)] : r;
}

/* ------------------------------------------------------------------ small tables (Library items, tools) */

const t = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, num = false): TCol => ({ id, label, kind, width, num });
function tablePage(name: string, noun: [string, string], columns: TCol[], rows: Record<string, string | number>[], total = rows.length, q?: ListQuery): TablePage {
  const r: TRow[] = rows.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
  return pageOf({ name, noun, total, columns }, r, q);
}
const PEOPLE_COLS = [t("company", "Company", "text", 190), t("person", "Person", "person"), t("title", "Title", "text", 220), t("email", "Work email", "email", 240)];
const leads = (from: number, n: number) => LEADS.slice(from, from + n).map((l) => ({ company: l.company, person: l.name, title: l.title, email: l.email || "" }));
const domainOf = (v: Record<string, string>) => (v.domain || "brightwellhealth.org").replace(/^https?:\/\//, "");

/* ------------------------------------------------------------------ campaigns */

function campaignRows(): CampaignRow[] {
  const sent = RESULTS.byCampaign.reduce((s, c) => s + c.sent, 0);
  const pos = RESULTS.byCampaign.reduce((s, c) => s + c.pos, 0);
  const ready = DRAFTS.filter((d) => d.state === "ready").length, red = DRAFTS.filter((d) => d.state === "red").length;
  const hiring = MY_PLAYS.find((p) => p.id === "hiring"), legal = LISTS.find((l) => l.id === "legal-q1"), hiringList = LISTS.find((l) => l.id === "hiring-dec");
  // A new company has no campaigns yet.
  if (!hiring || !legal || !hiringList || !RESULTS.byCampaign.length) return [];
  return [
    { id: "carriers-q1", name: "Carriers Q1", sub: "Mid-size carriers · 2 versions", on: true, art: "camp:carriers-q1", emailed: sent, positive: pos, waiting: 0,
      replyRate: RESULTS.rows.find((x) => x[0] === "Reply rate")?.[1] ?? "", held: MEETINGS.past.filter((m) => m.result === "Showed").length, booked: MEETINGS.upcoming.length,
      versions: RESULTS.byCampaign.map((c) => ({ name: c.name, reply: c.reply })) },
    { id: "legal-q1", name: "Legal ops Q1", sub: "Legal ops Q1 list · first send", on: true, art: "camp:legal-q1", emailed: 0, positive: 0, waiting: DRAFTS.length,
      drafts: DRAFTS.length, ready, red, listPeople: legal.rows },
    { id: "hiring", name: hiring.name, sub: `Play · ${hiring.when}`, on: hiring.status === "Live", art: "camp:hiring", emailed: 0, positive: 0, waiting: hiring.review,
      last: hiring.last, review: hiring.review, listName: "Hiring-signal outbound", listPeople: hiringList.rows },
  ];
}

/* ------------------------------------------------------------------ results */

function results() {
  const weeks = RESULTS.byWeek;
  const sent = weeks.reduce((s, w) => s + w.sent, 0), replies = weeks.reduce((s, w) => s + w.rep, 0);
  const none = { sent: 0, rep: 0 };
  const [prev, last] = [weeks.at(-2) ?? none, weeks.at(-1) ?? none];
  const rate = (r: number, s: number) => (s ? (r / s) * 100 : 0);
  let run = 0; const cumulativeSent = weeks.map((w) => (run += w.sent));
  return {
    fix: RESULTS.fix, stats: RESULTS.rows,
    // One source per number: the greeting's "last 7 days" and the Monday line's "last 30 days" are these rows.
    weekStats: !sent ? [] : [["Emailed", "212"], ["Reply rate", "4.2%"], ["Positive replies", "3"], ["Bounce rate", "0.9%"], ["People per lead", "71"], ["Meetings", "1"]] as [string, string][],
    goodStats: !sent ? [] : [["Emailed", "1,140"], ["Reply rate", "4.6%"], ["Positive replies", "9"], ["Bounce rate", "0.8%"], ["People per lead", "127"], ["Meetings", "4"]] as [string, string][],
    sent, replies, replyRate: `${rate(replies, sent).toFixed(1)}%`,
    positive: RESULTS.bySegment.reduce((s, x) => s + x.pos, 0), meetings: RESULTS.bySegment.reduce((s, x) => s + x.meet, 0),
    peoplePerLead: RESULTS.rows.find((x) => x[0] === "People per lead")?.[1] ?? "", upcomingMeetings: MEETINGS.upcoming.length,
    sentChange: prev.sent ? Math.round(((last.sent - prev.sent) / prev.sent) * 100) : 0,
    replyRateChange: +(rate(last.rep, last.sent) - rate(prev.rep, prev.sent)).toFixed(1),
    lastWeekReplies: last.rep, weeks, cumulativeSent, weeklyReplyRate: weeks.map((w) => rate(w.rep, w.sent)),
    byOffer: RESULTS.byOffer.map((o) => ({ ...o, ppl: Math.round(o.sent / Math.max(1, o.pos)) })), byCampaign: RESULTS.byCampaign,
  };
}

/* ------------------------------------------------------------------ everything else */

const PLAN_SOURCES: PlanSource[] = [
  { name: "TIA member directory", use: "Some senders use this", price: "$0.01 a page", state: "pulled", rows: "480 companies" },
  { name: "FMCSA carrier registry", use: "Few senders use this", price: "$0.02 a page", state: "pulled", rows: "92 companies" },
  { name: "Google Maps · 10 cities", use: "Most senders use this", price: "$0.02 a city" },
  { name: "Google results · \"in-house counsel\" freight", use: "Few senders use this", price: "$0.002 a search" },
  { name: "Our company index · 500 rows", use: "Most senders use this", price: "$12.00" },
  { name: "Government registries", use: "Not available yet", price: "", state: "off" },
];
const PLAY_STEPS: PlayStep[] = [
  { name: "Find US companies hiring a Legal Operations Manager or Contract Manager", tool: "Job boards", price: "$0.04 a company" },
  { name: "Check fit against Legal ops (200–2,000 people, in-house legal)", tool: "Judge", price: "$0.0005 a row" },
  { name: "Find the Head of Legal Ops or General Counsel", tool: "Our company index", price: "$0.02 a company" },
  { name: "Find and verify a work email", tool: "Waterfall · 6 tools", price: "$0.03 a found email" },
  { name: "Your AI writes a first line about the role they're hiring", tool: "Your AI" },
  { name: "Send to your Review", tool: "Outbound › Review" },
];
const CAMPAIGN_PLAN = {
  name: "Carriers Q1",
  steps: [
    { id: "who", name: "Who", line: "Mid-size carriers · 210 people", fields: [{ kind: "select" as const, id: "segment", label: "Segment", value: "Mid-size carriers", options: ["Mid-size carriers", "3PLs", "Brokers", "All of Legal ops Q1"] }, { kind: "select" as const, id: "sends", label: "Sends as", value: "Sarah Kim · Instantly", options: ["Sarah Kim · Instantly", "Jordan Lee · Instantly"] }] },
    { id: "offer", name: "Offer", line: "A/B: half get each", fields: [{ kind: "split" as const, id: "offer", label: "Offer A / Offer B", a: "Cut carrier contract review from a week to a day.", b: "Every clause and approval in one place, not 40 email threads.", share: 50 }, { kind: "select" as const, id: "framework", label: "Framework", value: "Problem → proof → soft ask", options: ["Problem → proof → soft ask", "Question first", "Short and direct"] }] },
    { id: "email1", name: "Email 1", line: "Subject and body vary per person", fields: [
      { kind: "spintax" as const, id: "subject", label: "Subject", value: "{Carrier redlines|Quarterly carrier renewals|Redlines by email}" },
      { kind: "spintax" as const, id: "open", label: "Opening", value: "{Hi|Hello} {first name}, {saw|noticed} {company}'s carrier network {grew|doubled} this year." },
      { kind: "text" as const, id: "ask", label: "The ask", value: "Worth a 15-minute look?" },
    ] },
    { id: "follow", name: "Follow-up", line: "After 3 days, same thread", fields: [{ kind: "select" as const, id: "wait", label: "Wait", value: "3 days", options: ["2 days", "3 days", "5 days"] }, { kind: "spintax" as const, id: "body", label: "Follow-up", value: "{Worth a look|Still worth a look}, or should I close this?" }] },
  ],
  versions: [{ id: "v2", label: "v2", when: "Today 10:20", by: "Sarah" }, { id: "v1", label: "v1", when: "Dec 5", by: "Your AI" }],
};
const blankPlan = () => ({ name: "New campaign", versions: [] as typeof CAMPAIGN_PLAN.versions,
  steps: CAMPAIGN_PLAN.steps.map((s) => ({ ...s, line: "", fields: s.fields.map((f) => ({ ...f, ...("value" in f ? { value: "" } : {}), ...("a" in f ? { a: "", b: "" } : {}), ...("options" in f && (f.id === "segment" || f.id === "sends") ? { options: [] } : {}) })) })) }) as unknown as typeof CAMPAIGN_PLAN;
const hugeReplies = () => LEADS.slice(0, 24).map((l, k) => ({ ...REPLIES[k % 3]!, id: `h${k}`, name: l.name, company: l.company, age: k < 2 ? `${7 + k * 4} min` : k < 10 ? `${k} h` : `${Math.ceil(k / 8)} d`, late: k < 2 }));


  const def: AreaDef = {
  views: {
    "outbound.flows": () => page({ total: OB_FLOWS.length, startCards: START_CARDS, moreStart: MORE_START }, OB_FLOWS),
    "outbound.work": (p: Params) => {
      const items = p.variant === "empty" ? OB_WORK.filter((w) => w.group !== "needs") : OB_WORK;
      const n = (g: string) => items.filter((w) => w.group === g).length;
      return page({ total: items.length, needs: n("needs"), running: n("running"), waiting: n("waiting"), scheduled: n("scheduled"), done: n("done"), lists: LISTS.slice(0, 4) }, items);
    },
    "outbound.lists": () => page({
      lists: LISTS.length, people: LISTS.reduce((s, l) => s + l.rows, 0), kept: LISTS.filter((l) => !!l.from).length,
      folders: ["Legal ops", "Inbound"].map((name) => ({ name, lists: LISTS.filter((l) => l.folder === name).length })),
    }, LISTS),
    "outbound.campaigns": () => {
      const rows = campaignRows();
      return page({ campaigns: rows.length, emailed: rows.reduce((s, c) => s + c.emailed, 0), positive: rows.reduce((s, c) => s + c.positive, 0), waiting: rows.reduce((s, c) => s + c.waiting, 0) }, rows);
    },
    "outbound.find": () => page({ shown: 14 }, (F.FOUND ?? LEADS).slice(0, 14)),
    "outbound.plan": () => page({ sources: PLAN_SOURCES.length }, PLAN_SOURCES),
    "outbound.icps": () => page({ total: ICPS.length }, ICPS),
    "outbound.plays": () => page({ live: MY_PLAYS.filter((p) => p.status === "Live").length, templates: TEMPLATES, groups: [...new Set(TEMPLATES.map((x) => x.group))] }, MY_PLAYS),
    "outbound.play": () => page({ steps: PLAY_STEPS }, LEADS.slice(0, 7)),
    "outbound.saved": () => page({ recipes: RECIPES, test: LEADS.slice(0, 3) }, SAVED),
    // The company's saved version of the plan (outbound.saveCampaignPlan), else the starting plan.
    // A real company (no DEMO_PLAN): the plan's steps with nothing filled in yet, even once it has campaign rows.
    "outbound.campaignPlan": () => page(F.CAMPAIGN_PLAN_SAVED ?? (F.DEMO_PLAN && campaignRows().length ? CAMPAIGN_PLAN : blankPlan())),
    "outbound.drafts": () => page({ total: DRAFTS.length, ready: DRAFTS.filter((d) => d.state === "ready").length, red: DRAFTS.filter((d) => d.state === "red").length }, DRAFTS),
    "outbound.replies": (p: Params) => {
      const hot = REPLIES.filter((r) => r.intent === "Interested");
      return page({ total: REPLIES.length, interested: hot.length, firstInterested: hot[0] ? { name: hot[0].name, age: hot[0].age } : null, moreInfo: REPLIES.filter((r) => r.intent === "More info").length, huge: p.variant === "huge" ? hugeReplies() : null }, REPLIES);
    },
    "outbound.meetings": () => page({ rate: MEETINGS.rate, held: MEETINGS.past.filter((m) => m.result === "Showed").length, booked: MEETINGS.upcoming.length, past: MEETINGS.past }, MEETINGS.upcoming),
    "outbound.results": () => page(results(), RESULTS.bySegment),
    "outbound.sending": () => page({ mailboxes: MAILBOXES.length, domains: DOMAINS }, MAILBOXES),
    "outbound.records": (p: Params) => {
      const rows = p.variant === "replied" ? ACCOUNTS.filter((a) => a.stage !== "Emailed" && a.stage !== "In a list") : ACCOUNTS;
      return page({ accounts: rows.length, people: LEADS.slice(0, 12) }, rows);
    },
    "outbound.columns": () => page({ order: WATERFALL.map((w) => w.tool).join(" → ") }, WATERFALL),
    "outbound.ops": () => page({ requests: OPS.requests }, OPS.clients),
    "outbound.profile": () => page(OUTBOUND_PROFILE),
  },
  things: {
    "outbound.campaign": (id: string) => {
      const campaign = campaignRows().find((c) => c.id === id) ?? campaignRows()[0]!;
      const play = MY_PLAYS.find((x) => x.id === "hiring")!;
      const found = LEADS.filter((l) => l.hiring !== "—").slice(0, play.found);
      return page({
        campaign, people: LEADS, drafts: DRAFTS, replies: REPLIES, upcoming: MEETINGS.upcoming, weeks: RESULTS.byWeek, byCampaign: RESULTS.byCampaign,
        found, toReview: DRAFTS.slice(0, play.review), play, list: id === "hiring" ? LISTS.find((l) => l.id === "hiring-dec") : LISTS.find((l) => l.id === "legal-q1"),
      });
    },
    "outbound.person": () => page({ person: LEADS[0]! }),
  },
  lists: {
    "outbound.leads": (q: ListQuery) => pageOf({ total: Number(q.params?.total ?? 412), columns: LIST_COLS, sources: LIST_SOURCES }, leadRows((q.params?.mode as GridMode) ?? "normal"), q),
    "outbound.list": (q: ListQuery) => {
      const i = Math.max(0, LISTS.findIndex((l) => l.id === q.params?.id));
      const l = LISTS[i];
      if (!l) return tablePage("List", ["person", "people"], PEOPLE_COLS, [], 0, q);
      // A list saved from Find leads holds its own people (their segment is the list's name).
      const own = LEADS.filter((x) => x.segment === l.name).map((x) => ({ company: x.company, person: x.name, title: x.title, email: x.email || "" }));
      return tablePage(l.name, ["person", "people"], PEOPLE_COLS, own.length ? own : leads(i % 6, 18), own.length || l.rows, q);
    },
    "outbound.accountsTable": (q: ListQuery) => tablePage("Outbound accounts", ["account", "accounts"], [t("company", "Account", "text", 220), t("icp", "ICP", "pick", 140), t("stage", "Outreach", "pick", 140), t("last", "Last touch", "text", 180)],
      ACCOUNTS.map((a) => ({ company: a.company, icp: a.icp, stage: a.stage, last: a.last })), 420, q),
    "outbound.people": (q: ListQuery) => tablePage("Outbound people", ["person", "people"], PEOPLE_COLS, leads(0, 24), 1182, q),
    "outbound.savedColumn": (q: ListQuery) => {
      const s = SAVED.find((x) => x.id === q.params?.id) ?? SAVED[0];
      if (!s) return tablePage("Saved column", ["list", "lists"], [t("list", "Used in", "text", 220)], [], 0, q);
      return tablePage(s.name, ["list", "lists"], [t("list", "Used in", "text", 220), t("state", "State", "pick", 100), t("cost", "Cost", "text", 120)], ["Legal ops Q1", "Mid-size carriers", "Webinar leads Nov"].map((list) => ({ list, state: s.state, cost: s.cost })), 3, q);
    },
    "outbound.recipe": (q: ListQuery) => {
      const r = RECIPES.find((x) => x.id === q.params?.id) ?? RECIPES[0];
      if (!r) return tablePage("Recipe", ["step", "steps"], [t("step", "Step", "text", 240)], [], 0, q);
      return tablePage(r.name, ["step", "steps"], [t("step", "Step", "text", 240), t("from", "From", "text", 160)], [{ step: "Company details", from: "Our company index" }, { step: "Tech stack", from: "BuiltWith" }, { step: "Research angle", from: "Your AI" }], 3, q);
    },
  },
  actions: {
    "outbound.tool.people": (v) => tablePage(`${v.role} at ${domainOf(v)}`, ["person", "people"], [t("name", "Person", "person"), t("title", "Title", "text", 240), t("email", "Work email", "email", 240)],
      [["Owen Hart", "Director, Legal Operations"], ["Maya Chen", "Head of Legal Ops"], ["Nina Patel", "Contracts Manager"]].map(([name, title]) => ({ name: name!, title: title!, email: `${name!.split(" ")[0]!.toLowerCase()}@${domainOf(v)}` }))),
    "outbound.tool.email": (v) => tablePage(`Email for ${v.name}`, ["result", "results"], [t("tool", "Tool", "text", 160), t("result", "Result", "email", 260), t("state", "State", "text", 140)],
      [{ tool: "Blitz", result: "—", state: "Not found" }, { tool: "Kitt", result: `${String(v.name).split(" ")[0]!.toLowerCase()}@${domainOf(v)}`, state: "Verified" }]),
    "outbound.tool.company": (v) => tablePage(domainOf(v), ["field", "fields"], [t("field", "Field", "text", 160), t("value", "Value", "text", 280)], [["Employees", "1,980"], ["Industry", "Freight & logistics"], ["Location", "Chicago, IL"], ["Founded", "1998"], ["Funding", "Private"]].map(([field, value]) => ({ field: field!, value: value! }))),
    "outbound.tool.tech": (v) => tablePage(`Tech stack · ${domainOf(v)}`, ["tool", "tools"], [t("tool", "Tool", "text", 200), t("kind", "Kind", "pick", 160)], [["Salesforce", "CRM"], ["DocuSign", "E-signature"], ["Slack", "Chat"], ["Ironclad", "Contracts"]].map(([tool, kind]) => ({ tool: tool!, kind: kind! }))),
    "outbound.tool.hiring": (v) => tablePage(`Hiring: ${v.role}`, ["company", "companies"], [t("company", "Company", "text", 220), t("job", "Job", "text", 240), t("posted", "Posted", "date", 110)], LEADS.slice(0, 8).map((l, i) => ({ company: l.company, job: String(v.role), posted: `Dec ${6 - (i % 5)}` }))),
    "outbound.tool.research": (v) => tablePage(String(v.q), ["source", "sources"], [t("answer", "Answer", "text", 220), t("source", "Source", "url", 260), t("conf", "Confidence", "pick", 120)], [{ answer: "Yes · 1 GC, 2 counsel", source: "halcyonbio.com/about/leadership", conf: "High" }, { answer: "Hiring a Legal Ops lead", source: "linkedin.com/jobs", conf: "Medium" }]),
    "outbound.tool.engagers": () => tablePage("Post engagers", ["person", "people"], PEOPLE_COLS, leads(4, 16)),
    "outbound.tool.maps": (v) => tablePage(`${v.what} in ${v.cities}`, ["business", "businesses"], [t("name", "Business", "text", 220), t("city", "City", "text", 140), t("site", "Website", "url", 220)], LEADS.slice(6, 14).map((l, i) => ({ name: l.company, city: String(v.cities).split(",")[i % 3]!.trim(), site: l.domain }))),
    "outbound.tool.lookalikes": () => tablePage("Lookalikes", ["company", "companies"], [t("company", "Company", "text", 220), t("why", "Why it's alike", "text", 300)], LEADS.slice(10, 18).map((l) => ({ company: l.company, why: `${l.employees.toLocaleString("en-US")} people · ${l.segment.toLowerCase()} · in-house legal` }))),
  },
};
  return def;
}
