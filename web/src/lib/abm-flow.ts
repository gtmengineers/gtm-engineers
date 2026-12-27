// ABM as its own agent, stage-led. Marketing picks and warms the accounts with sales' sign-off; sales sells in their
// own tools and gets a copy of what happened. Every account has one stage. This file is the model and the demo data;
// the store and actions are in lib/abm-flow-store.tsx, the stage engine in lib/abm-engine.ts. Pure: no React.
import type { LiSetup } from "./li-spec";
import type { Rules, Signal } from "./abm-engine";
import type { Angle, Report } from "./report";
import type { Graph } from "./abm-graph";
import { fmtClock, fmtDay as usDay, fmtWeekdayTime } from "./dates";

export type Stage = "target" | "aware" | "interested" | "sales" | "opportunity" | "won";
export const STAGES: Stage[] = ["target", "aware", "interested", "sales", "opportunity", "won"];
export const STAGE_LABEL: Record<Stage, string> = { target: "Target", aware: "Aware", interested: "Interested", sales: "Sales working", opportunity: "Opportunity", won: "Won" };
/** The rule for each stage (shown in hovers, the Plan and the flow). */
export const STAGE_RULE: Record<Stage, string> = {
  target: "Fits your plan, no signal yet",
  aware: "Has seen you: an ad, content or one visit",
  interested: "Shows interest: pricing, repeat visits, several people",
  sales: "Buying signal: a demo request or a reply",
  opportunity: "Open deal in HubSpot",
  won: "Closed won in HubSpot",
};
export const STAGE_OWNER: Record<Stage, string> = { target: "Marketing", aware: "Marketing", interested: "Marketing · in the weekly copy", sales: "Sales · handed off right away", opportunity: "Sales", won: "Sales" };
export const STAGE_TINT: Record<Stage, string> = { target: "#c9c9d1", aware: "#8ea0f4", interested: "#e0a93b", sales: "#e5683c", opportunity: "#1f9d6b", won: "#0f6b4a" };
export const STUCK_DAYS = 30;
export const stuckable = (s: Stage) => s === "aware" || s === "interested";

export type Role = "Champion" | "Economic buyer" | "Technical" | "User" | "Procurement";
export const ROLES: Role[] = ["Champion", "Economic buyer", "Technical", "User", "Procurement"];

export type SourceKey = "web" | "li" | "person" | "ig" | "jobs" | "news" | "ads" | "reviews" | "media";
export const SOURCES: { key: SourceKey; label: string; short: string }[] = [
  { key: "web", label: "Website and pricing", short: "Site" },
  { key: "li", label: "LinkedIn company page", short: "in" },
  { key: "person", label: "People on LinkedIn", short: "in" },
  { key: "ig", label: "Instagram", short: "IG" },
  { key: "jobs", label: "Jobs", short: "Jobs" },
  { key: "news", label: "News and funding", short: "News" },
  { key: "ads", label: "Ad libraries", short: "Ad" },
  { key: "reviews", label: "Reviews", short: "★" },
  { key: "media", label: "YouTube, blog, podcast", short: "YT" },
];

export type Schedule = { kind: "daily" | "days" | "weekly"; days?: string[]; time: string };
export const scheduleLabel = (s: Schedule) => s.kind === "daily" ? `Daily, ${fmtClock(s.time)}` : s.kind === "weekly" ? `Weekly, Monday ${fmtClock(s.time)}` : `${(s.days ?? []).join(" + ")}, ${fmtClock(s.time)}`;
export const SCHEDULES: { key: string; label: string; s: Schedule }[] = [
  { key: "daily", label: "Daily", s: { kind: "daily", time: "7:00" } },
  { key: "tuth", label: "Tue + Thu", s: { kind: "days", days: ["Tue", "Thu"], time: "10:00" } },
  { key: "mowe", label: "Mon + Wed", s: { kind: "days", days: ["Mon", "Wed"], time: "10:00" } },
  { key: "weekly", label: "Weekly", s: { kind: "weekly", time: "7:00" } },
];
export const scheduleKey = (s: Schedule) => SCHEDULES.find((x) => scheduleLabel(x.s) === scheduleLabel(s))?.key ?? "custom";

export type Move = { to: Stage; at: string; why: string; by: string };
export type Person = { id: string; name: string; title: string; role?: Role; source: string; email?: string; emailOk?: boolean; engagement: "engaged" | "reached" | "none"; latest?: string; linkedin?: string; joined?: { at: string; from: string; usedUs?: boolean };
  /** "Still works there": when their job was last checked before an email, and where they went if they left */
  checkedAt?: string; left?: string };
export type Finding = { id: string; at: string; source: SourceKey; title: string; detail?: string; why?: string; used?: boolean; /** where it was seen, to check it */ url?: string };
export type Check = { id: string; at: string; found: number };
export type Note = { id: string; at: string; by: string; kind: "agent" | "marketing" | "sales"; text: string };
export type SalesTouch = { at: string; text: string };
export type Research = {
  goal: string; goalFrom: string;
  help: { who: string; goal: string; fit: string; proof: string }[];
  sells: [string, string][];
  position: { now: string; was?: string; changed?: string; read: string };
  howSell: [string, string][];
  doing: [string, string][];
  channels: { src: SourceKey; name: string; handle: string; followers: string; change: string; posts: string; about: string; last: string }[];
  ads: [string, string, string][];
  people: { name: string; title: string; what: string; about: string; at: string }[];
};
export type Handoff = { at: string; to: string; accepted?: string; notNow?: string; holdUntil?: string; /** live: when the worker sent it to the rep, or why it couldn't */ sent?: string; sendError?: string;
  /** live: where it went in Slack ("Dana O." directly, or the channel) */ via?: string;
  /** the brief as the marketer checked and edited it; empty = the written one */ brief?: string };
/** The brief the rep gets: the marketer's edit when there is one, else written from the account (Slack bold marks). */
export function handoffBrief(a: Account, dm: boolean): string {
  if (a.handoff?.brief?.trim()) return a.handoff.brief.trim();
  const first = a.owner.split(" ")[0];
  const who = a.people.filter((p) => p.role).map((p) => `${p.name} (${p.role})`).join(", ") || "No buying group yet";
  const miss = missingRoles(a);
  return [
    `*${a.name}* is ready for sales${dm ? "" : `, ${first}`} · ${STAGE_LABEL[a.stage]}`,
    `*Why now:* ${a.history.at(-1)?.why ?? a.latest}`,
    ...(a.report?.angle?.text ? [`*Angle:* ${a.report.angle.text}`] : []),
    `*Buying group:* ${who}${miss.length && miss.length < ROLES.length ? ` · missing ${miss.join(", ").toLowerCase()}` : ""}`,
    `*Next:* ${a.next.text}`,
    `Agreed: you take it within 1 working day. Log your first touch in HubSpot and we'll count it as accepted.`,
  ].join("\n");
}
/** What really happened to a hand-off: sent in Slack and where, not sent and why, or waiting. */
export function handoffLine(h: Handoff, slackOn: boolean, now = Date.now()): { ok: boolean; text: string } {
  if (h.sent) return { ok: true, text: `Sent in Slack${h.via ? ` to ${h.via}` : ""}` };
  if (h.sendError) return { ok: false, text: `Not sent: ${h.sendError}` };
  if (h.holdUntil && new Date(h.holdUntil).getTime() > now) return { ok: true, text: "Brief waiting for your check" };
  if (!slackOn) return { ok: false, text: "Not sent: Slack not connected · tell them yourself" };
  return { ok: true, text: "Sending in Slack" };
}
export type Account = {
  id: string; name: string; domain: string; industry: string; employees: number; place: string;
  owner: string; stage: Stage; history: Move[]; latest: string; /** Paused by marketing: plays stop for it until resumed */ paused?: { at: string; by: string; why?: string }; /** LinkedIn company found by name; null = none */ liOrg?: { urn: string; name: string } | null;
  next: { who: "marketing" | "sales"; text: string };
  people: Person[]; others: Person[];
  research: Research; findings: Finding[]; checks: Check[]; schedule?: Schedule; seenAt: string;
  notes: Note[]; sales: SalesTouch[]; handoff?: Handoff; deal?: { amount: number; opened: string };
  signals?: Signal[]; priority?: Priority; lockUntil?: string; comments?: Comment[];
  /** live: the HubSpot company it is, and what we last wrote to it (so unchanged cards aren't rewritten). */
  crm?: { id: string; ownerId?: string; pushed?: string; /** The same company in Zoho CRM (its Accounts id), when linked. */ zohoId?: string };
  /** LinkedIn ads for this company: LinkedIn's per-company results for the last 30 days, approximate and 12–24 h late;
   * by day for the Journey. Never per person.
   */
  ads?: AccountAds;
  /** The latest research report, with what changed since the last one and the angle from the customer's Claude. */
  report?: Report & { at: string; angle?: Angle; changes?: string[] };
  /** Earlier reports, newest first (summary and what changed). */
  reports?: { at: string; summary: string; changes: string[] }[];
  /** "Run a check now": the worker runs it on its next pass and clears this. */
  checkAsked?: string;
  /** a play asked for the missing buying roles; the worker searches, adds them and clears this */
  peopleAsked?: { roles: string[]; at: string; play?: string };
  /** Why it was picked and by whom (Plan your accounts shows it). */
  picked?: { why: string; by: string };
  /** "Building a new team": when its job posts were last read */
  jobsRead?: string;
  /** The ICPs it fits: one, or two for a company in both; none = the plan's first ICP */
  icps?: string[];
};
/** An event the customer goes to: its exhibitor or speaker list, matched to accounts, starts "Before the event". */
export type AbmEvent = { id: string; name: string; date: string; url?: string; pasted?: string; matched: string[]; loadedAt?: string; note?: string; loadAsked?: string };
export type AccountAds = { campaignId: string; at: string; impressions: number; clicks: number; spend: number; days: { d: string; seen: number; clicks: number }[] };
/** People at a company LinkedIn can show the buying-group ads to: about 4 in 10 employees (demo estimate; live: LinkedIn's
 *  audience count). LinkedIn needs 300 in a campaign. */
export const members = (employees: number) => Math.round(employees * 0.4);
export type Lookalike = { name: string; domain: string; industry: string; employees: number; fit: number; customer?: boolean; liOrg?: { urn: string; name: string } | null };
/** Companies like the targets that aren't on the list (demo; live: Outbound's company records scored on Who you sell to). */
export const LOOKALIKES: Lookalike[] = [
  { name: "Harbor Creative", domain: "harborcreative.co", industry: "Agencies", employees: 280, fit: 91 },
  { name: "Northlight Studio", domain: "northlight.studio", industry: "Agencies", employees: 310, fit: 88 },
  { name: "Pine & Lark", domain: "pineandlark.com", industry: "Agencies", employees: 240, fit: 84 },
  { name: "Bright Forge", domain: "brightforge.co", industry: "Agencies", employees: 260, fit: 90, customer: true },
  { name: "Saltmarsh Agency", domain: "saltmarsh.agency", industry: "Agencies", employees: 330, fit: 79 },
  { name: "Ledger & Vale", domain: "ledgerandvale.com", industry: "Software", employees: 200, fit: 86 },
  { name: "Quarry Systems", domain: "quarrysystems.io", industry: "Software", employees: 240, fit: 82 },
  { name: "Tern Software", domain: "ternsoftware.com", industry: "Software", employees: 150, fit: 80 },
  { name: "Ashby Logistics", domain: "ashbylogistics.com", industry: "Logistics", employees: 260, fit: 85 },
  { name: "Fenwick Freight", domain: "fenwickfreight.com", industry: "Logistics", employees: 300, fit: 81 },
  { name: "Holt Carriers", domain: "holtcarriers.com", industry: "Logistics", employees: 180, fit: 78 },
  { name: "Sorrel Health", domain: "sorrelhealth.com", industry: "Health", employees: 220, fit: 83 },
  { name: "Brook Clinics", domain: "brookclinics.com", industry: "Health", employees: 260, fit: 80 },
  { name: "Merrow Legal", domain: "merrowlegal.com", industry: "Legal", employees: 160, fit: 84 },
  { name: "Thorne & Pike", domain: "thorneandpike.com", industry: "Legal", employees: 210, fit: 82 },
];

export type StepKind = "data" | "ai" | "to";
export type Cell = { state: "ok" | "wait" | "run" | "off"; v: string; s?: string };
export type Play = {
  id: string; name: string; stage: Stage; stops: string; on: boolean;
  steps: { key: string; name: string; kind: StepKind; sub: string }[];
  cells: Record<string, Record<string, Cell>>;
  page?: { accountId: string; title: string; body: string; uses: string[]; url: string; approved?: string };
  /** The steps as a timeline (the builder); published as `steps`. */
  flow?: BStep[]; draft?: BStep[]; version?: number;
  /** The play as blocks on a canvas: the published graph, and a draft of the next version. */
  graph?: Graph; gdraft?: Graph;
};
export type Candidate = { id: string; name: string; domain: string; by: string; why: string; fits: boolean; whyNot?: string; starts: Stage; owner: string; decision?: "agreed" | "dropped"; /** its ICPs */ icps?: string[] };
export type Plan = {
  quarter: string; from: string; to: string;
  goal: { opps: number; accounts: number; budget: number; perRep: number };   // 0 = not set: goals start blank
  yes: string[]; no: string[]; fitFrom: string;
  checks: Record<"hot" | "interested" | "cold", Schedule>;
  signed: { marketing?: { who: string; at: string }; /** `markedBy`: the marketer ticked "sales agreed"; sales hasn't confirmed it themselves */ sales?: { who: string; at: string; markedBy?: string } };
  lead: string; salesLead: string; reps: string[];
  /** The ICPs this plan covers; none = every active ICP */
  icps?: string[];
};
/** The plan's sign-off in plain words: never "signed by both" when only the marketer marked it. */
export const signOffWord = (p: Plan) => !p.signed.marketing || !p.signed.sales ? "waiting for sign-off" : p.signed.sales.markedBy ? "sales marked agreed by you" : "signed by both";
export type Priority = "1:1" | "1:few" | "1:many";
export type Comment = { id: string; at: string; by: string; text: string; from?: "Slack" };
export type Campaign = { id: string; name: string; stage: Stage; accountId?: string; /** 1:1 under 300 members: similar companies, by fit */ lookalikes?: Lookalike[]; industry?: string; creativeId?: string; daily: number; status: "live" | "ready" | "off" | "waiting"; impressions: number; clicks: number; spend: number; since?: string; until?: string; /** Everything LinkedIn asks for */ li?: LiSetup; /** where it stands on LinkedIn */ linkedin?: LiPush; /** a play asked for the LinkedIn draft to be made or updated */ pushAsked?: string };
/** A campaign on the customer's LinkedIn ad account: created as a draft, started by someone who can approve. */
export type LiPush = {
  state: "draft" | "on_hold" | "active" | "paused" | "error"; account: string; currency: string; at: string;
  groupUrn?: string; campaignUrn?: string; creativeUrn?: string; postUrn?: string; adHash?: string; audience?: number;
  /** companies LinkedIn couldn't find by name (left out of targeting) */ notFound?: string[]; /** targeted on LinkedIn */ companies?: string[]; tla?: "ok" | "needs_approval";
  error?: string; startedAt?: string; syncAt?: string;
};
/** A step in a play's timeline. */
export type BKind = "when" | "do" | "wait" | "if" | "after";
export type BStep = { id: string; kind: BKind; tpl?: string; text: string; who?: "Agent" | "Your Claude" | "The rep"; approval?: string; uses?: string[]; only?: "all" | "1:1 and 1:few" | "1:1"; days?: number };
export type Task = { id: string; text: string; owner: string; due: string; done?: boolean; note?: string; week: "last" | "this"; accountId?: string };
export type HandoffSet = { /** live (092): the Slack channel for the team (hand-offs go to the rep directly) */ channel?: string; check: boolean; holdHours: number; remindDays: number; escalateDays: number; repCap: number; reasons: { text: string; then: string }[] };
export type Limits = { adsPerWeek: number; postsPerWeek: number; mailPerMonth: number; outboundOwner: boolean; outboundWaitDays: number; quietFrom: string; quietTo: string };
export type TeamRole = "Admin" | "Marketing" | "Sales manager" | "Rep" | "Viewer";
export const TEAM_ROLES: [TeamRole, string][] = [["Admin", "Everything"], ["Marketing", "Edits, no approvals"], ["Sales manager", "Signs, assigns"], ["Rep", "Accepts, from Slack"], ["Viewer", "Sees it"]];
export type Member = { id: string; name: string; title: string; role: TeamRole; email?: string; invited?: string };
export type Creative = { id: string; name: string; stage: Stage; accountId?: string; headline: string; sub: string; tint: string; status: "approved" | "waiting"; /** the finished ad picture */ img?: string; /** the ad's intro text, as published (never its label) */ intro?: string };
export type LandingPage = {
  id: string; name: string; stage: Stage; kind: "1:1" | "1:few" | "default"; accountId?: string; accounts: number; status: "live" | "waiting" | "paused";
  h1: string; sub: string; cta: string; proof: string; uses: string[]; visits: number; visitors: { name: string; title: string; visits: number; at: string }[];
};
/** One row in setup step 3 (Find accounts). */
export type Find = { id: string; name: string; domain: string; employees: number; industry: string; fit: number; why: string; signal: string; tab: "fit" | "site" | "like" | "hubspot"; /** the ICPs whose search found it */ icps?: string[] };
export type Setup = { step: 1 | 2 | 3 | 4 | 5; done: boolean; signs: string[]; picked: string[]; connected: { hubspot: boolean; slack: boolean; tag: boolean; linkedin: boolean };
  /** the customer's own mail tools: Lob / PostGrid for printed postcards, Thanks.io for handwritten cards, Goody /
   * Snappy for gifts; "test" keys send nothing for real. mailSigned: a webhook signing secret is saved (never the
   * secret).
   */
  /** ABM emails: the customer's Instantly campaign approved emails are added to */
  emailCampaign?: { id: string; name: string; /** which sending tool: Instantly or Smartlead; Instantly when missing */ app?: "instantly" | "smartlead" };
  mailTools?: Partial<Record<MailVia, "test" | "live">>; mailSigned?: Partial<Record<MailVia, boolean>>; tag?: TagRules; /** the ad account's currency */ liCurrency?: string };
/** The daily email to each rep: their hot accounts, weekday mornings. */
/** live: the worker's view of the tools. Owners come from HubSpot; the log keeps the last 30 runs. */
export type SyncState = {
  owners?: { id: string; name: string; email: string }[];
  propsAt?: string; hubspotAt?: string; digestSent?: Record<string, string>;
  /** Setup step 3's "Accounts that fit" search: the Who you sell to it ran for, when, and why it last failed. */
  fitsFor?: string; fitsTried?: string; fitsAt?: string; fitsErr?: string;
  /** The person asked for companies that fit these ICPs, after seeing the price; cleared when done. */
  fitsAsked?: { at: string; icps: string[] };
  log: { at: string; tool: "hubspot" | "slack" | "email" | "research"; ok: boolean; text: string }[];
};
export type Digest = { on: boolean; zero: boolean; time: string };
export const DIGEST: Digest = { on: true, zero: false, time: "08:30" };
/** Which website visits count: pages to ignore, and whether your own staff are left out. */
export type TagRules = { ignore: string[]; staff: boolean };
export const TAG_RULES: TagRules = { ignore: ["/careers", "/blog", "/support"], staff: true };
export type AbmFlow = {
  v: 1; plan: Plan; accounts: Account[]; /** Taken off the list: kept for Undo */ removedAccounts?: Account[]; plays: Play[]; candidates: Candidate[]; nextList: { signed?: string; meeting: string };
  weekly: { at: string; decisions: string; sent?: string };
  digest?: Digest;
  /** live: what the worker did with the company's tools, newest first (shown under Settings › Connections). */
  sync?: SyncState;
  setup: Setup; finds: Find[]; campaigns: Campaign[]; creatives: Creative[]; pages: LandingPage[];
  rules?: Rules; ruleDraft?: Rules; ruleVersions?: Rules[];
  firstSteps?: { approved?: boolean; journey?: boolean }; tasks?: Task[]; handoffSet?: HandoffSet; limits?: Limits; team?: Member[]; reportSent?: string;
  /** demo: the made-up company is showing ("See a sample"), not the customer's own setup */
  sample?: boolean;
  /** Mail and gifts from plays: each waits for a person's yes, then goes out on the customer's own account. */
  mail?: MailItem[];
  /** Rep posts and briefs from plays: written by the customer's Claude, then a person approves. */
  asks?: Ask[];
  /** when the older account plays were moved onto the canvas */
  legacyMoved?: string;
  /** when the older account plays' run history was copied onto their canvas plays, and the rest moved paused */
  legacyCarried?: string;
  /** "Tell the rep" from plays: sent by the worker in Slack (the note on the account is always there). */
  tells?: Tell[];
  /** Events whose lists start "Before the event". */
  events?: AbmEvent[];
  /** When each signal-play reader last ran, and what it found. */
  signalRuns?: Partial<Record<"engaged" | "jobs" | "g2" | "events", { at: string; note: string }>>;
};
/** kind "page" (live): the account's version of the customer's hosted page, written by their Claude and approved
 * in Pages.
 */
export type Ask = { id: string; playId: string; nodeId: string; accountId: string; stepKey: string; kind: "post" | "brief" | "page" | "email";
  /** email: who it's to; subject and body written by the customer's Claude; sent through the Outbound sender */
  to?: { personId: string; name: string; email: string; title?: string; role?: string }; subject?: string; sentAt?: string; sendError?: string; uses?: string[]; status: "writing" | "waiting" | "approved" | "skipped"; text?: string; at: string; by?: string; note?: string; pageId?: string; link?: string;
  /** email: when the two checks ran (still works there; not already talking); writing waits for it */
  checked?: string };
export type Tell = { id: string; accountId: string; owner: string; text: string; at: string; sent?: string; error?: string };
/** A US postal address (Lob's fields). */
export type Addr = { line1: string; line2?: string; city: string; state: string; zip: string };
/** One piece of mail or one gift a play wants to send. Lob prints postcards to an address; Goody sends a gift by
 * email and the person types their own address. Nothing goes until someone approves it.
 */
export type MailVia = "lob" | "goody" | "postgrid" | "thanks" | "snappy";
export const MAIL_NAME: Record<MailVia, string> = { lob: "Lob", goody: "Goody", postgrid: "PostGrid", thanks: "Thanks.io", snappy: "Snappy" };
export const MAIL_KIND: Record<MailItem["kind"], string> = { postcard: "Postcard", card: "Handwritten card", gift: "Gift" };
/** What the tool says happened after it was sent (webhooks). Gifts: opened → accepted → shipped → delivered. */
export type Delivery = "in_transit" | "delivered" | "returned" | "opened" | "accepted" | "shipped" | "failed";
const DELIVERY_RANK: Record<Delivery, number> = { in_transit: 1, opened: 1, accepted: 2, shipped: 3, delivered: 4, returned: 5, failed: 5 };
/** Apply what a tool's webhook said; never steps back (an old "in transit" after "delivered" is ignored). True when it changed. */
export function applyDelivery(m: MailItem, d: Delivery, at: string, note?: string): boolean {
  if (m.delivery && (m.delivery === d || DELIVERY_RANK[m.delivery] > DELIVERY_RANK[d])) return false;
  m.delivery = d; m.deliveryAt = at; if (d === "delivered") m.deliveredAt = at; if (note) m.deliveryNote = note.slice(0, 160);
  return true;
}
/** "Delivered Nov 14", "Returned to sender · check the address", "Gift accepted". */
export function deliveryWords(m: MailItem): string {
  const day = (iso?: string) => (iso ? new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");
  switch (m.delivery) {
    case "in_transit": return "In the mail";
    case "delivered": return `Delivered ${day(m.deliveredAt ?? m.deliveryAt)}`.trim();
    case "returned": return "Returned to sender · check the address";
    case "opened": return "Gift opened";
    case "accepted": return "Gift accepted";
    case "shipped": return "Gift shipped";
    case "failed": return `Didn't arrive${m.deliveryNote ? ` · ${m.deliveryNote}` : ""}`;
    default: return "";
  }
}
export type MailItem = {
  id: string; playId: string; runId: string; nodeId: string; accountId: string; stepKey: string;
  to: { name: string; title?: string; email?: string; company: string }; address?: Addr;
  via: MailVia; kind: "postcard" | "card" | "gift"; message: string; gift?: { id: string; name: string; price?: number };
  status: "waiting" | "approved" | "sent" | "failed" | "skipped" | "unknown"; at: string; by?: string; sentAt?: string;
  ref?: string; expected?: string; link?: string; note?: string; test?: boolean;
  /** from the tool's webhook: where it is now, when that was said, when it arrived, and why it stopped */
  delivery?: Delivery; deliveryAt?: string; deliveredAt?: string; deliveryNote?: string;
};
// Buying signals anyone can use. The hiring one is built from the
// ideal customer's job titles in setup (hireSign); research matches job posts on its words.
export const SIGNS = ["New leader in a buying role", "Raised money", "Opening a new office", "Visited pricing"];
export const hireSign = (titles?: string[]) => titles?.length ? `Hiring for ${titles.slice(0, 2).join(" or ")} roles` : "Hiring for the roles you sell to";
/** The buying signals, worked out from the ICP: hiring and a
 *  new leader in its job titles, growing at its company size, expanding in its countries, and pricing-page visits. */
export function signalsFor(icp?: { titles?: string[]; employees_min?: number; employees_max?: number; countries?: string[] }): string[] {
  const t = icp?.titles ?? [];
  const size = icp?.employees_max ? (icp.employees_max >= 100000 ? `${(icp.employees_min ?? 1).toLocaleString("en-US")}+ people` : `${(icp.employees_min ?? 1).toLocaleString("en-US")}–${icp.employees_max.toLocaleString("en-US")} people`) : "";
  const where = (icp?.countries ?? []).slice(0, 2).join(" or ");
  return [hireSign(t), t[0] ? `New ${t[0]} joined` : "New leader in a buying role", size ? `Growing fast at ${size}` : "Growing headcount fast",
    (icp?.employees_max ?? 0) <= 500 ? "Raised money" : "", where ? `Opening an office in ${where}` : "Opening a new office", "Visited pricing"].filter(Boolean);
}
/** Buying signals for every ICP the plan covers, each once. */
export const signalsForAll = (icps: { titles?: string[]; employees_min?: number; employees_max?: number; countries?: string[] }[]): string[] =>
  [...new Set((icps.length ? icps : [undefined]).flatMap((i) => signalsFor(i)))];
/** "Find companies that fit": companies per ICP, and the usual cost of one ICP's search with each company's facts and
 *  fit check (about $0.50 search, up to 1 cent facts and $0.0005 judging per company). Shown before anything is spent. */
export const FIT_SEARCH = 25, FIT_SEARCH_USD = 0.5 + FIT_SEARCH * (0.01 + 0.0005);
/** ICP ids already searched for companies that fit (sync.fitsFor holds "id:settings" per ICP). */
export const fitsSearched = (s?: { fitsFor?: string }) => new Set((s?.fitsFor ?? "").split("|").filter(Boolean).map((k) => k.split(":")[0]!));
export const fitWord = (f: number) => (f >= 0.7 ? "keep" : f >= 0.45 ? "unsure" : "drop");

// ---- dates -------------------------------------------------------------------------------------------------------
export const DAY = 864e5;
const ago = (d: number, h = 10) => { const t = new Date(Date.now() - d * DAY); t.setHours(h, 0, 0, 0); return t.toISOString(); };
export const daysSince = (iso?: string) => (iso ? Math.max(0, Math.floor((Date.now() - new Date(iso).getTime()) / DAY)) : 0);
export const fmtDay = (iso?: string) => (iso ? usDay(iso) : "");
export const fmtWhen = (iso?: string) => (iso ? fmtWeekdayTime(iso) : "");
/** A date picked in a form ("2026-11-16") as people read it in the US: "Nov 16, 2026". */
export const usDate = (d?: string) => (d ? new Date(`${d}T12:00:00`).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" }) : "");
export const uid = () => Math.random().toString(36).slice(2, 10);
export const initials = (n: string) => n.replace(/\./g, "").split(/\s+/).map((x) => x[0]).join("").slice(0, 2).toUpperCase();

// ---- derived rules -----------------------------------------------------------------------------------------------
export const enteredAt = (a: Account) => a.history[a.history.length - 1]?.at ?? ago(0);
export const daysInStage = (a: Account) => daysSince(enteredAt(a));
export const isStuck = (a: Account) => stuckable(a.stage) && daysInStage(a) >= STUCK_DAYS;
// The stage an account starts in when ABM starts isn't a move: only changes after that first placement count.
const placedOnly = (a: Account) => a.history.length > 1 && new Date(a.history[a.history.length - 1]!.at).getTime() - new Date(a.history[0]!.at).getTime() < 60_000;
export const movedThisWeek = (a: Account) => a.history.length > 1 && daysInStage(a) < 7 && !placedOnly(a);
/** ABM started in the last 7 days: pace and spend wait a week before judging. */
export const justStarted = (st: AbmFlow) => !!st.nextList.signed && Date.now() - new Date(st.nextList.signed).getTime() < 7 * DAY;
export const movedFrom = (a: Account): Stage | undefined => (a.history.length > 1 ? a.history[a.history.length - 2]!.to : undefined);
export const newFindings = (a: Account) => a.findings.filter((f) => f.at > a.seenAt);
export const rolesFilled = (a: Account) => ROLES.filter((r) => a.people.some((p) => p.role === r)).length;
export const missingRoles = (a: Account) => ROLES.filter((r) => !a.people.some((p) => p.role === r));
export const scheduleFor = (st: AbmFlow, a: Account): Schedule => a.schedule ?? (a.stage === "sales" || a.stage === "opportunity" || a.stage === "won" ? st.plan.checks.hot : a.stage === "interested" ? st.plan.checks.interested : st.plan.checks.cold);
export const lastCheck = (a: Account) => a.checks[0];
export const nextCheckLabel = (s: Schedule) => s.kind === "daily" ? `Tomorrow, ${fmtClock(s.time)}` : s.kind === "weekly" ? `Monday, ${fmtClock(s.time)}` : `${s.days?.[0] ?? "Tue"}, ${fmtClock(s.time)}`;
export const pagesWaiting = (st: AbmFlow) => st.plays.filter((p) => p.on).flatMap((p) => Object.entries(p.cells).flatMap(([acc, row]) => Object.entries(row).filter(([, c]) => c.state === "wait").map(([step]) => ({ play: p, accountId: acc, step }))));
/** Everything waiting for your approval, once each: play steps (pages are counted on the page itself), pages, creatives. */
/** A step whose draft the customer's AI is still writing (or waits for the AI to be connected): not an approval yet. */
const stillWriting = (st: AbmFlow, x: { play: Play; accountId: string; step: string }) => {
  const ask = (st.asks ?? []).find((y) => y.playId === x.play.id && y.accountId === x.accountId && y.stepKey === x.step);
  return ask ? ask.status === "writing" : /writing/i.test(x.play.cells[x.accountId]?.[x.step]?.v ?? "");
};
/** How many drafts are still being written (Home shows "Writing (n)",). */
export const writingCount = (st: AbmFlow) => pagesWaiting(st).filter((x) => x.step !== "page" && stillWriting(st, x)).length;
export const approvals = (st: AbmFlow) => {
  const cells = pagesWaiting(st).filter((x) => x.step !== "page" && !stillWriting(st, x)).map((x) => ({ kind: (/page/i.test(x.play.steps.find((s) => s.key === x.step)?.name ?? "") ? "page" : "step") as "page" | "step", title: `${x.play.steps.find((s) => s.key === x.step)?.name ?? "Step"} for ${st.accounts.find((a) => a.id === x.accountId)?.name ?? ""}`, href: `/abm/plays/${x.play.id}?account=${x.accountId}&step=${x.step}` }));
  const pages = st.pages.filter((p) => p.status === "waiting").map((p) => ({ kind: "page" as const, title: `Page for ${p.name}`, href: `/abm/pages?p=${p.id}` }));
  const creatives = st.creatives.filter((c) => c.status === "waiting").map((c) => ({ kind: "creative" as const, title: `Creative: ${c.name}`, href: `/abm/creatives` }));
  const campaigns = st.campaigns.filter((c) => c.status === "waiting").map((c) => ({ kind: "campaign" as const, title: `Campaign: ${c.name}`, href: `/abm/ads/${c.id}` }));
  return [...cells, ...pages, ...creatives, ...campaigns];
};
/** What waits on you, counted the way ABM's home lists it (lib/your-turn): each approval, then one item each for
 * stuck accounts, late hand-offs, briefs to check, accounts going quiet with sales and visitors to confirm.
 */
export const needsYou = (st: AbmFlow) => {
  const stuck = st.accounts.filter(isStuck).length; const pages = approvals(st).length;
  const late = st.accounts.filter((a) => a.handoff && !a.handoff.accepted && !a.handoff.notNow && daysSince(a.handoff.at) >= 1).length;
  const held = st.accounts.filter((a) => a.handoff?.holdUntil && !a.handoff.accepted).length;
  const quiet = st.accounts.filter((a) => a.stage === "sales" && a.handoff?.accepted && daysInStage(a) >= 10).length;
  const min = st.rules?.matchMin ?? 0.7;
  const unsure = st.accounts.some((a) => (a.signals ?? []).some((x) => x.match !== undefined && x.match < min && !x.confirmed && !x.ignored));
  return { stuck, pages, late, total: pages + [stuck, late, held, quiet].filter((n) => n > 0).length + (unsure ? 1 : 0) };
};
export const counts = (st: AbmFlow) => Object.fromEntries(STAGES.map((s) => [s, st.accounts.filter((a) => a.stage === s).length])) as Record<Stage, number>;
export const movedIn = (st: AbmFlow) => Object.fromEntries(STAGES.map((s) => [s, st.accounts.filter((a) => a.stage === s && movedThisWeek(a)).length])) as Record<Stage, number>;
/** The quarter's week (demo: Q4 is in week 5; a list started from zero is in week 1). */
export const WEEKS = 13;
/** Week of the quarter, from the plan's start (a start more than a quarter ago is next year's: week 1). */
export const quarterWeek = (st: AbmFlow) => { const d = (Date.now() - new Date(`${st.plan.from} ${new Date().getFullYear()}`).getTime()) / DAY; return d >= 0 && d < 92 ? Math.floor(d / 7) + 1 : 1; };
/** When the quarter started: `week - 1` weeks and a few days ago. */
export const quarterStart = (st: AbmFlow) => Date.now() - ((quarterWeek(st) - 1) * 7 + 3) * DAY;
/** The stage an account was in at a moment, from its history. */
export const stageAt = (a: Account, t: number): Stage | undefined => { let s: Stage | undefined; for (const m of a.history) if (new Date(m.at).getTime() <= t) s = m.to; return s; };
export const pipeline = (st: AbmFlow) => st.accounts.reduce((n, a) => n + (a.deal?.amount ?? 0), 0);
/** Accounts that reached at least `s` (from their history). */
export const reached = (st: AbmFlow, s: Stage) => st.accounts.filter((a) => a.history.some((m) => STAGES.indexOf(m.to) >= STAGES.indexOf(s))).length;

// ---- demo data ---------------------------------------------------------------------------------------------------
const slug = (n: string) => n.toLowerCase().replace(/[^a-z0-9]+/g, "");
type Seed = [name: string, stage: Stage, days: number, owner: string, roles: number, latest: string, from: Stage | "", next: string, industry: string, employees: number];
const SEEDS: Seed[] = [
  ["Ridge Systems", "opportunity", 2, "Dana O.", 4, "Deal opened in HubSpot · $50k", "sales", "Case study ads to all 4", "Software", 180],
  ["Pebble Studio", "opportunity", 9, "Ivy K.", 3, "Second meeting held", "", "Business case page for the CFO", "Agencies", 140],
  ["Meadow Studio", "sales", 1, "Dana O.", 4, "Ryan P. (CFO) requested a demo", "interested", "Find someone in procurement", "Agencies", 296],
  ["Halo Logistics", "sales", 6, "Ivy K.", 3, "Paige S. booked a strategy session", "", "Invite to the Nov 20 roundtable", "Logistics", 220],
  ["Birch Systems", "sales", 12, "Dana O.", 3, "Replied to Dana O.", "", "Send the renewal report by mail", "Software", 90],
  ["Glow Labs", "interested", 2, "Marcus L.", 2, "3 people on pricing this week", "aware", "Find the economic buyer", "Health", 60],
  ["Salt Works", "interested", 8, "Marcus L.", 3, "Downloaded the renewal report", "", "Invite to the Nov 20 roundtable", "Legal", 85],
  ["Tide Health", "interested", 11, "Marcus L.", 2, "Visited /integrations twice", "", "Case study ads", "Health", 150],
  ["Nova Health", "interested", 34, "Ivy K.", 5, "Last visit 3 weeks ago", "", "New angle: security ads", "Health", 240],
  ["Marlow Studio", "aware", 3, "Ivy K.", 0, "Clicked an ad", "target", "Find the buying group", "Agencies", 45],
  ["Vela Software", "aware", 4, "Marcus L.", 0, "Clicked an ad", "target", "Find the buying group", "Software", 210],
  ["Fern Works", "aware", 15, "Dana O.", 3, "One visit to the blog", "", "Thought-leadership ads", "Legal", 70],
  ["Lumen Health", "aware", 19, "Marcus L.", 1, "Watched the webinar replay", "", "Thought-leadership ads", "Health", 110],
  ["Quill Partners", "aware", 22, "Ivy K.", 4, "One visit to /security", "", "Thought-leadership ads", "Legal", 65],
  ["Kite Software", "aware", 27, "Dana O.", 5, "Opened the newsletter", "", "Thought-leadership ads", "Software", 130],
  ["Juniper Studio", "aware", 31, "Marcus L.", 1, "Saw 6 ads, no visit", "", "Change the ad: it isn’t landing", "Agencies", 55],
  ["Willow Studio", "target", 33, "Dana O.", 0, "–", "", "Find the buying group", "Agencies", 40],
  ["Aspen Partners", "target", 33, "Ivy K.", 2, "–", "", "Thought-leadership ads", "Legal", 75],
  ["Copper Studio", "target", 33, "Marcus L.", 0, "–", "", "Find the buying group", "Agencies", 140],
  ["Ember Studio", "target", 33, "Marcus L.", 4, "–", "", "Thought-leadership ads", "Agencies", 95],
  ["Slate Partners", "target", 33, "Dana O.", 0, "–", "", "Find the buying group", "Legal", 120],
  ["Orbit Labs", "target", 33, "Ivy K.", 3, "–", "", "Thought-leadership ads", "Health", 300],
  ["Clover Studio", "target", 33, "Ivy K.", 3, "–", "", "Thought-leadership ads", "Agencies", 60],
  ["Cobalt Capital", "target", 33, "Dana O.", 3, "–", "", "Thought-leadership ads", "Software", 160],
];
const SALES_NEXT: Record<string, string> = { "Ridge Systems": "Proposal due Fri", "Pebble Studio": "Pricing call Mon", "Meadow Studio": "Demo Thu", "Halo Logistics": "Send proposal", "Birch Systems": "Book a meeting" };
const FIRST = ["Alex", "Sam", "Jordan", "Paige", "Tom", "Maya", "Leo", "Nina", "Omar", "Ruth"];
const TITLE: Record<Role, string> = { Champion: "Head of Operations", "Economic buyer": "CFO", Technical: "IT Lead", User: "Contract Manager", Procurement: "Procurement Lead" };

function genericResearch(name: string, industry: string, employees: number): Research {
  return {
    goal: `Grow ${industry.toLowerCase()} revenue without adding admin as the team passes ${Math.round(employees / 50) * 50} people.`,
    goalFrom: "Their site, LinkedIn page and job posts",
    help: [{ who: "Operations", goal: "Fewer contracts slipping through", fit: "Every contract in one list with owners", proof: "Brightline: 11 missed renewals a year → 0" },
           { who: "Finance", goal: "No surprise renewals", fit: "Alerts 90 days before notice dates", proof: "Setup in a week" }],
    sells: [["Products", `${industry} services for mid-size companies`], ["Clients", "Mostly US, some UK"]],
    position: { now: `“${industry} that grows with you”`, read: "No change in the last 90 days." },
    howSell: [["Motion", "Sales team, demo first"], ["Front door", "“Book a call”"]],
    doing: [["Hiring", "Sales and operations roles"], ["Growth", `${employees} people`]],
    channels: [{ src: "li", name: "LinkedIn page", handle: `/company/${slug(name)}`, followers: `${(employees * 9).toLocaleString("en-US")}`, change: "+40", posts: "1 a week", about: "Hiring, company news", last: "6 d" },
               { src: "web", name: "Blog", handle: `${slug(name)}.com/blog`, followers: "–", change: "–", posts: "Monthly", about: "Customer stories", last: "3 wk" }],
    ads: [["LinkedIn", "None found", "–"], ["Meta", "None found", "–"]],
    people: [],
  };
}

const MEADOW: Research = {
  goal: "Win bigger, regulated clients from two offices without losing track of contracts.",
  goalFrom: "From their Enterprise page, new positioning, the contracts manager job and Ryan P.’s posts",
  help: [
    { who: "Ryan P. · CFO", goal: "Cash kept, no surprise renewals", fit: "Alerts 90 days before every notice date", proof: "Brightline: 11 missed renewals a year → 0" },
    { who: "Noah R. · Ops", goal: "One place for both offices", fit: "Every contract in one list, owners per office", proof: "Setup in a week, imports spreadsheets" },
    { who: "New contracts manager", goal: "Get on top of it in month one", fit: "Ready-made renewal calendar", proof: "Onboarding call in week one" },
  ],
  sells: [["Products", "Brand, web and campaign work for B2B companies"], ["New", "Enterprise retainer for 500+ person clients"], ["Pricing", "Projects from $40k · retainers from $15k a month"], ["Clients", "Fintech and health · 120 active contracts"]],
  position: { now: "“The growth agency for regulated B2B brands”", was: "“A creative studio for ambitious brands”", changed: ago(22), read: "Moving upmarket and into regulated industries: more contracts, more compliance." },
  howSell: [["Motion", "Founder-led sales plus 2 account managers"], ["Front door", "“Book a strategy call” · no pricing page"], ["Partners", "HubSpot partner · Webflow partner"], ["Events", "Hosts a London breakfast series, monthly"]],
  doing: [["Hiring", "Contracts manager · 2 account managers · head of finance ops"], ["Growth", "London office (Sept) · 296 people, up 18% this year"], ["Leadership", "New COO from Ogilvy (Aug)"], ["Funding", "None · profitable, founder-owned"]],
  channels: [
    { src: "li", name: "LinkedIn page", handle: "/company/meadow-studio", followers: "4,200", change: "+180", posts: "3 a week", about: "Client launches, hiring, London", last: "2 d" },
    { src: "ig", name: "Instagram", handle: "@meadowstudio", followers: "1,100", change: "+60", posts: "2 a week", about: "Team, office life, work samples", last: "5 d" },
    { src: "media", name: "YouTube", handle: "Meadow Studio", followers: "320", change: "+12", posts: "1 a month", about: "Client case films", last: "3 wk" },
    { src: "web", name: "Blog", handle: "meadowstudio.com/journal", followers: "–", change: "–", posts: "Weekly", about: "Agency growth, regulated marketing", last: "4 d" },
    { src: "web", name: "Newsletter", handle: "“The Regulated Brief”", followers: "~2,000", change: "–", posts: "Monthly", about: "Launched last month", last: "2 wk" },
    { src: "reviews", name: "Reviews", handle: "Clutch", followers: "4.8 (52)", change: "+2", posts: "–", about: "Praised for speed and senior team", last: "1 wk" },
  ],
  ads: [["LinkedIn", "6 running", "Hiring ads for London · no product ads"], ["Meta", "2 running", "Instagram: London launch event"], ["Google", "None found", "–"]],
  people: [
    { name: "Ryan P.", title: "CFO", what: "2 posts", about: "Cash flow, the second office", at: ago(3) },
    { name: "Noah R.", title: "Head of Operations", what: "1 comment", about: "On a post about contract chaos · liked our case study", at: ago(7) },
    { name: "Marcus P.", title: "IT Lead", what: "–", about: "No public activity", at: "" },
    { name: "Lena K.", title: "Contract Manager", what: "New job", about: "Joined 3 weeks ago", at: ago(21) },
  ],
};
const MEADOW_FINDINGS: Finding[] = [
  { id: "f1", at: ago(2, 10), source: "jobs", title: "Hiring a contracts manager", detail: "London · “own renewals across both offices, today in spreadsheets”", why: "Exactly the problem we solve. Good reason for Dana to call this week." },
  { id: "f2", at: ago(3, 10), source: "person", title: "Ryan P. (CFO) posted about cash flow", detail: "“Opening a second office taught us how many contracts auto-renew without anyone noticing.”", why: "Use his words in the business case page." },
  { id: "f3", at: ago(5, 10), source: "web", title: "New “Enterprise” page on their site", detail: "They now sell a retainer for 500+ person clients", why: "Bigger clients means more contracts to track." },
  { id: "f4", at: ago(6, 10), source: "ig", title: "Instagram: London office launch party", detail: "3 posts, 240 likes · team photos, 14 new faces", why: "They are growing fast in London." },
  { id: "f0", at: ago(22, 10), source: "web", title: "Homepage now says “growth agency for regulated B2B brands”", detail: "Was “A creative studio for ambitious brands”", why: "Moving upmarket." },
];
const NEW_FOR: Record<string, [SourceKey, string, string][]> = {
  "Glow Labs": [["jobs", "Hiring an ops lead", "“bring order to vendor contracts”"], ["web", "3 people on pricing this week", "From the website tag"], ["li", "Posted about opening a second lab", "LinkedIn company page"]],
  "Halo Logistics": [["person", "New VP Finance joined", "From a 3PL with 900 people"], ["news", "Opening a second warehouse", "Local news, Reno"]],
  "Tide Health": [["ads", "Started LinkedIn ads", "Recruiting nurses, 4 ads"]],
  "Ridge Systems": [["news", "Announced a partnership with a payroll vendor", "Press release"]],
  "Vela Software": [["jobs", "Hiring a contracts manager", "Posted this week"]],
};

/** A pool of things a check can find, used by Run now in the demo. */
export const DEMO_FINDS: [SourceKey, string, string, string][] = [
  ["person", "A buying-group member shared a post on renewals", "Public LinkedIn post", "A natural opener for the rep."],
  ["web", "Pricing page changed", "New “Teams” plan", "They are moving upmarket."],
  ["jobs", "Posted a finance operations role", "Mentions “vendor contracts”", "Fresh need for what we sell."],
  ["ig", "Instagram: new office photos", "Team is growing", "Growth means more contracts."],
  ["news", "Mentioned in a local business story", "Expansion plans", "Timing for a check-in."],
];

function seedAccount([name, stage, days, owner, k, latest, from, next, industry, employees]: Seed, i: number): Account {
  const id = slug(name);
  const enter = ago(days);
  const history: Move[] = [{ to: "target", at: stage === "target" ? enter : ago(33), why: "On the Q4 list", by: "Sam K." }];
  const path = STAGES.slice(1, STAGES.indexOf(stage) + 1);
  path.forEach((s, j) => {
    const at = j === path.length - 1 ? enter : ago(Math.max(days + (path.length - 1 - j) * 6, days + 1));
    const why = s === stage ? (from ? latest : latest) : s === "aware" ? "Clicked an ad" : s === "interested" ? "Two people on pricing" : s === "sales" ? "Requested a demo" : "Deal opened in HubSpot";
    history.push({ to: s, at, why, by: s === "opportunity" ? "HubSpot" : "Agent" });
  });
  const people: Person[] = (name === "Glow Labs" ? (["Champion", "User"] as Role[]) : ROLES.slice(0, k)).map((r, j) => ({ id: `${id}-p${j}`, name: `${FIRST[(i + j) % FIRST.length]} ${String.fromCharCode(65 + ((i * 3 + j) % 26))}.`, title: TITLE[r], role: r, source: j % 3 === 2 ? "Added by Ana R." : "Found by agent", emailOk: j % 4 !== 3, engagement: stage === "target" ? "none" : j === 0 ? "engaged" : "reached" }));
  const research = name === "Meadow Studio" ? MEADOW : genericResearch(name, industry, employees);
  const findings: Finding[] = name === "Meadow Studio" ? MEADOW_FINDINGS : (NEW_FOR[name] ?? []).map(([src, t, d], j) => ({ id: `${id}-f${j}`, at: ago(1 + j, 10), source: src, title: t, detail: d, why: "" }));
  const a: Account = {
    id, name, domain: `${id}.com`, industry, employees, place: name === "Meadow Studio" ? "London and New York" : "United States",
    owner, stage, history, latest, next: SALES_NEXT[name] ? { who: "sales", text: SALES_NEXT[name]! } : { who: "marketing", text: next },
    people, others: [], research, findings, checks: [{ id: `${id}-c1`, at: ago(0, 7), found: name === "Meadow Studio" ? 1 : 0 }, { id: `${id}-c0`, at: ago(2, 7), found: findings.length ? 1 : 0 }],
    seenAt: ago(8), notes: [], sales: [],
  };
  if (name === "Meadow Studio") {
    a.people = [
      { id: "ms-noah", name: "Noah R.", title: "Head of Operations", role: "Champion", source: "Found by agent", emailOk: true, engagement: "engaged", latest: "Visited pricing twice", linkedin: "linkedin.com/in/noah-r" },
      { id: "ms-ravi", name: "Ryan P.", title: "CFO", role: "Economic buyer", source: "Found by agent", emailOk: true, engagement: "engaged", latest: "Asked for a demo", linkedin: "linkedin.com/in/ravi-p" },
      { id: "ms-marcus", name: "Marcus P.", title: "IT Lead", role: "Technical", source: "Added by Ana R.", emailOk: true, engagement: "reached", latest: "Saw 3 ads" },
      { id: "ms-lena", name: "Lena K.", title: "Contract Manager", role: "User", source: "Added by Dana O. (HubSpot)", emailOk: false, engagement: "none", latest: "Started 3 weeks ago" },
    ];
    a.others = [{ id: "ms-tom", name: "Tom S.", title: "Design Director", source: "Found by agent", engagement: "none", latest: "Liked our case study" }, { id: "ms-amy", name: "Amy W.", title: "Office Manager, London", source: "Found by agent", engagement: "none" }];
    a.history = [{ to: "target", at: ago(33), why: "On the Q4 list", by: "Sam K." }, { to: "aware", at: ago(26), why: "Clicks on the LinkedIn ad (by company)", by: "Agent" }, { to: "interested", at: ago(13), why: "Noah R. and Ryan P. on pricing", by: "Agent" }, { to: "sales", at: ago(1), why: "Ryan P. requested a demo", by: "Agent" }];
    a.notes = [
      { id: "n1", at: ago(1), by: "Dana O.", kind: "sales", text: "Ryan wants a demo before their Q1 budget (from HubSpot)" },
      { id: "n2", at: ago(7), by: "Ana R.", kind: "marketing", text: "Noah reads everything on renewals; skip product ads, use case studies" },
    ];
    a.sales = [{ at: ago(-2), text: "Demo with Ryan P. · booked by Dana O." }, { at: ago(1), text: "Dana O. accepted the hand-off" }, { at: ago(8), text: "Dana O. emailed Noah R. · opened" }];
    a.handoff = { at: ago(1, 10), to: "Dana O.", accepted: ago(1, 11) };
    a.seenAt = ago(9);
  }
  if (name === "Halo Logistics") a.handoff = { at: ago(6), to: "Ivy K.", accepted: ago(5) };
  if (name === "Birch Systems") a.handoff = { at: ago(12), to: "Dana O.", accepted: ago(11) };
  if (name === "Ridge Systems") { a.deal = { amount: 50000, opened: ago(2) }; a.handoff = { at: ago(14), to: "Dana O.", accepted: ago(14) }; }
  if (name === "Pebble Studio") { a.deal = { amount: 60000, opened: ago(9) }; a.handoff = { at: ago(20), to: "Ivy K.", accepted: ago(18) }; }
  return a;
}

const step = (key: string, name: string, kind: StepKind, sub: string) => ({ key, name, kind, sub });
function demoPlays(): Play[] {
  return [
    { id: "warm", name: "Warm up new accounts", stage: "target", stops: "it moves to Aware", on: true, steps: [step("people", "Find people", "data", "Buying roles"), step("research", "Research", "ai", "Weekly"), step("aud", "Audience", "to", "LinkedIn ads"), step("ads", "Thought-leadership ads", "to", "LinkedIn")], cells: {} },
    { id: "proof", name: "Show them proof", stage: "aware", stops: "it moves to Interested", on: true, steps: [step("research", "Research", "ai", "Weekly"), step("ads", "Proof ads", "to", "LinkedIn"), step("post", "Rep post", "ai", "You approve")], cells: {} },
    {
      id: "group", name: "Win the buying group", stage: "interested", stops: "it moves to Sales working", on: true,
      steps: [step("people", "Find people", "data", "Buying roles"), step("research", "Research", "ai", "Tue + Thu"), step("aud", "Audience", "to", "LinkedIn ads"), step("page", "Page", "ai", "You approve"), step("invite", "Roundtable", "to", "Ads + rep")],
      cells: {
        glowlabs: { people: { state: "ok", v: "2 of 5", s: "Finding 3 more" }, research: { state: "ok", v: "3 new", s: "Updated Thu" }, aud: { state: "ok", v: "Synced", s: "2 people" }, page: { state: "wait", v: "Waiting for you", s: "Draft ready" }, invite: { state: "run", v: "Queued", s: "After the page" } },
        saltworks: { people: { state: "ok", v: "3 of 5" }, research: { state: "ok", v: "Up to date", s: "Updated Thu" }, aud: { state: "ok", v: "Synced", s: "3 people" }, page: { state: "ok", v: "Live", s: "6 views" }, invite: { state: "ok", v: "Said yes", s: "20 Nov" } },
        tidehealth: { people: { state: "ok", v: "2 of 5" }, research: { state: "ok", v: "1 new", s: "Updated Thu" }, aud: { state: "ok", v: "Synced", s: "2 people" }, page: { state: "ok", v: "Live", s: "2 views" }, invite: { state: "ok", v: "Invited", s: "No answer yet" } },
        novahealth: { people: { state: "ok", v: "5 of 5" }, research: { state: "ok", v: "Up to date", s: "Updated Thu" }, aud: { state: "ok", v: "Synced", s: "5 people" }, page: { state: "ok", v: "Live", s: "0 views in 3 weeks" }, invite: { state: "run", v: "Paused", s: "New angle first" } },
      },
      page: { accountId: "glowlabs", url: "fernway.io/for/glow-labs", title: "Glow Labs, three people looked at renewals this week.",
        body: "You’re hiring an ops lead to “bring order to vendor contracts”. Here is how Brightline went from 11 missed renewals a year to 0, and what that would look like for a 60-person lab.",
        uses: ["Ops lead job post", "3 people on pricing this week", "No competitor named"] },
    },
    {
      id: "rep", name: "Back up the rep", stage: "sales", stops: "a deal opens", on: true,
      steps: [step("research", "Research", "ai", "Daily"), step("case", "Business case page", "ai", "You approve"), step("mail", "Mail a useful resource", "to", "Direct mail"), step("brief", "Brief for the rep", "ai", "To the owner")],
      cells: {
        meadowstudio: { research: { state: "ok", v: "4 new", s: "Updated today" }, case: { state: "wait", v: "Waiting for you", s: "For Thursday’s demo" }, mail: { state: "run", v: "Ready", s: "Ships Mon" }, brief: { state: "ok", v: "Sent", s: "To Dana O." } },
        halologistics: { research: { state: "ok", v: "2 new", s: "Updated today" }, case: { state: "ok", v: "Live", s: "3 views" }, mail: { state: "ok", v: "Delivered" }, brief: { state: "ok", v: "Sent", s: "To Ivy K." } },
        birchsystems: { research: { state: "ok", v: "Up to date" }, case: { state: "run", v: "Writing", s: "On your Claude" }, mail: { state: "run", v: "Ready" }, brief: { state: "ok", v: "Sent", s: "To Dana O." } },
      },
    },
    { id: "close", name: "Help close", stage: "opportunity", stops: "it is won or lost", on: true, steps: [step("ads", "Case study ads", "to", "LinkedIn"), step("case", "Business case page", "ai", "You approve")], cells: {} },
  ];
}

export function demoFlow(): AbmFlow {
  const accounts = SEEDS.map(seedAccount);
  return {
    v: 1,
    plan: {
      quarter: "Q4", from: "Oct 1", to: "Dec 31", goal: { opps: 6, accounts: 24, budget: 6000, perRep: 10 },
      yes: ["20–500 people", "Agencies, legal services or software", "Renewals in spreadsheets", "Sells in the US or UK"],
      no: ["Already a customer", "On a multi-year contract tool", "Under 20 people"], fitFrom: "From 38 won and 21 lost deals in HubSpot, last 18 months",
      checks: { hot: { kind: "daily", time: "7:00" }, interested: { kind: "days", days: ["Tue", "Thu"], time: "10:00" }, cold: { kind: "weekly", time: "7:00" } },
      signed: { marketing: { who: "Ana R.", at: ago(36) }, sales: { who: "Sam K.", at: ago(35) } },
      lead: "Ana R.", salesLead: "Sam K.", reps: ["Dana O.", "Ivy K.", "Marcus L."],
    },
    accounts, plays: demoPlays(),
    candidates: [
      { id: "c1", name: "Harbor Studio", domain: "harborstudio.com", by: "Agent", why: "140 people · visited pricing twice", fits: true, starts: "interested", owner: "Marcus L.", decision: "agreed" },
      { id: "c2", name: "Pine Legal", domain: "pinelegal.com", by: "Agent", why: "Like Brightline · 85 people", fits: true, starts: "target", owner: "Dana O.", decision: "agreed" },
      { id: "c3", name: "Brightwater Legal", domain: "brightwaterlegal.com", by: "Sam K.", why: "Ivy K. met them at SaaStr", fits: true, starts: "aware", owner: "Ivy K.", decision: "agreed" },
      { id: "c4", name: "Orbit Software", domain: "orbitsoftware.com", by: "Agent", why: "Hiring a contracts manager", fits: true, starts: "target", owner: "Marcus L." },
      { id: "c5", name: "Lumen Agency", domain: "lumenagency.com", by: "Agent", why: "Visited /integrations", fits: true, starts: "aware", owner: "Ivy K." },
      { id: "c6", name: "Northwind Legal", domain: "northwindlegal.com", by: "Sam K.", why: "Big logo, the AE wants it", fits: false, whyNot: "On a multi-year contract tool", starts: "target", owner: "–", decision: "dropped" },
    ],
    nextList: { meeting: "Thu, Dec 18" },
    weekly: { at: "Tue", decisions: "" },
    setup: { step: 5, done: true, signs: ["Renewals in spreadsheets", "Hiring ops or contracts roles", "Opening a new office"], picked: [], connected: { hubspot: true, slack: true, tag: true, linkedin: true } },
    finds: demoFinds(),
    ...demoAds(),
    sample: true,
  };
}

function demoAds(): Pick<AbmFlow, "campaigns" | "creatives" | "pages"> {
  return {
    creatives: [
      { id: "cr-target", name: "Target · warm up", stage: "target", headline: "“Renewals shouldn’t be a surprise.”", sub: "Thought leader · founder’s post", intro: "Most teams find out a contract renewed after the notice date passed. We built Fernway so that never happens to you again.", tint: "linear-gradient(135deg,#1e3a8a,#3d4ee6)", status: "approved" },
      { id: "cr-aware", name: "Aware · proof", stage: "aware", headline: "11 missed renewals a year → 0", sub: "Brightline case study", intro: "Brightline used to miss 11 renewals a year. Since moving their contracts to Fernway, they haven’t missed one.", tint: "linear-gradient(135deg,#0f6b4a,#1f9d6b)", status: "approved" },
      { id: "cr-int", name: "Interested · report", stage: "interested", headline: "The 2026 renewal report", sub: "Download for agencies and legal", intro: "How 400 agencies and legal teams handle renewals in 2026, and what the fastest ones do differently.", tint: "linear-gradient(135deg,#9a5b00,#e0a93b)", status: "approved" },
      { id: "cr-ms", name: "Meadow Studio · 1:1", stage: "sales", accountId: "meadowstudio", headline: "Two offices. One contract list.", sub: "Names Meadow Studio · from research", intro: "Meadow Studio runs two offices on one set of vendor contracts. Fernway keeps them in one list, with an owner for each.", tint: "linear-gradient(135deg,#7f1d1d,#be185d)", status: "waiting" },
      { id: "cr-opp", name: "Opportunity · close", stage: "opportunity", headline: "Alerts 90 days before every notice date", sub: "Business case", intro: "Fernway flags every notice date 90 days out, so nothing renews by surprise.", tint: "linear-gradient(135deg,#134e4a,#0f8a5f)", status: "approved" },
    ],
    campaigns: [
      { id: "ca-ms", name: "Meadow Studio · 1:1", stage: "sales", accountId: "meadowstudio", creativeId: "cr-ms", daily: 30, status: "live", impressions: 3120, clicks: 14, spend: 210 },
      { id: "ca-int", name: "Interested · agencies and legal", stage: "interested", creativeId: "cr-int", daily: 40, status: "live", impressions: 1870, clicks: 3, spend: 236 },
      { id: "ca-aware", name: "Aware · all industries", stage: "aware", creativeId: "cr-aware", daily: 25, status: "live", impressions: 2960, clicks: 2, spend: 240 },
      { id: "ca-target", name: "Target · warm up", stage: "target", creativeId: "cr-target", daily: 25, status: "ready", impressions: 0, clicks: 0, spend: 0 },
      { id: "ca-opp", name: "Opportunity · help close", stage: "opportunity", creativeId: "cr-opp", daily: 20, status: "off", impressions: 0, clicks: 0, spend: 0 },
    ],
    pages: [
      { id: "pg-ms", name: "Meadow Studio", stage: "sales", kind: "1:1", accountId: "meadowstudio", accounts: 1, status: "live", h1: "Meadow Studio: one contract list for London and New York", sub: "Alerts 90 days before every notice date.", cta: "See it with your contracts", proof: "Brightline (80 people) went from 11 missed renewals a year to 0.", uses: ["Opened a London office", "Hiring a contracts manager"], visits: 46, visitors: [{ name: "Ryan P.", title: "CFO", visits: 3, at: ago(2) }, { name: "Noah R.", title: "Head of Operations", visits: 2, at: ago(13) }, { name: "Someone from Meadow Studio", title: "", visits: 41, at: ago(0) }] },
      { id: "pg-juniper", name: "Juniper Studio", stage: "aware", kind: "1:1", accountId: "juniperstudio", accounts: 1, status: "waiting", h1: "Juniper Studio: vendor contracts your ops team can find", sub: "Every supplier contract, with reminders before anything renews.", cta: "See it with your contracts", proof: "Brightline (80 people) went from 11 missed renewals a year to 0.", uses: ["Saw 6 ads, no visit: lead with the problem, not the product", "Hiring an ops coordinator (job post)"], visits: 0, visitors: [] },
      { id: "pg-glow", name: "Glow Labs", stage: "interested", kind: "1:1", accountId: "glowlabs", accounts: 1, status: "waiting", h1: "Glow Labs, three people looked at renewals this week.", sub: "You’re hiring an ops lead to “bring order to vendor contracts”. Here is how Brightline did it.", cta: "Book a 20-minute walk-through", proof: "Brightline went from 11 missed renewals a year to 0.", uses: ["Ops lead job post", "3 people on pricing this week", "No competitor named"], visits: 0, visitors: [] },
      { id: "pg-agencies", name: "Agencies · Interested and later", stage: "interested", kind: "1:few", accounts: 6, status: "live", h1: "Contract management for growing agencies", sub: "Client contracts, freelancer agreements and renewals in one list.", cta: "See it with your contracts", proof: "Brightline went from 11 missed renewals a year to 0.", uses: ["Industry: agencies"], visits: 212, visitors: [] },
      { id: "pg-legal", name: "Legal services", stage: "aware", kind: "1:few", accounts: 5, status: "live", h1: "Every engagement letter, every renewal date", sub: "For legal services teams of 20–500.", cta: "See it with your contracts", proof: "Pine & Co cut renewal admin by half.", uses: ["Industry: legal services"], visits: 158, visitors: [] },
      { id: "pg-default", name: "Everyone else on the list", stage: "target", kind: "default", accounts: 8, status: "live", h1: "Contract management for teams of 20–500", sub: "Every contract in one place, with a reminder before anything renews.", cta: "Book a demo", proof: "Brightline, Alder Freight, Corvo", uses: ["Default for the list"], visits: 390, visitors: [] },
    ],
  };
}

function demoFinds(): Find[] {
  const f = (name: string, employees: number, industry: string, fit: number, why: string, signal: string, tab: Find["tab"]): Find => ({ id: slug(name), name, domain: `${slug(name)}.com`, employees, industry, fit, why, signal, tab });
  return [
    f("Harbor Studio", 140, "Agencies", 0.92, "Visited pricing twice", "Site visit", "site"), f("Pine Legal", 85, "Legal services", 0.88, "Like Brightline (customer)", "Lookalike", "like"),
    f("Orbit Software", 210, "Software", 0.86, "Hiring a contracts manager", "Job post", "fit"), f("Lumen Agency", 60, "Agencies", 0.81, "Visited /integrations", "Site visit", "site"),
    f("Brightwater Legal", 120, "Legal services", 0.79, "Opened a London office", "News", "fit"), f("Cedar Partners", 300, "Software", 0.77, "Renewals in spreadsheets (job post)", "Job post", "fit"),
    f("Willow Health", 110, "Healthcare", 0.74, "Like Brightline (customer)", "Lookalike", "like"), f("Alder Group", 95, "Agencies", 0.72, "In HubSpot, closed-lost last year", "HubSpot", "hubspot"),
    f("Marlow Health", 180, "Healthcare", 0.55, "Fits size, unclear need", "–", "fit"), f("Kite Studio", 35, "Agencies", 0.52, "Small team, growing", "Hiring", "fit"),
    f("Northwind Legal", 400, "Legal services", 0.21, "On a multi-year contract tool", "–", "fit"), f("Atlas Group", 1400, "Software", 0.12, "Over 500 people", "–", "hubspot"),
  ];
}

/** The demo from zero (Settings › Start from zero): setup step 1, no accounts yet. */
export function zeroFlow(): AbmFlow {
  const d = demoFlow();
  return {
    ...d, sample: false, accounts: [], candidates: [], nextList: { meeting: "Thu" },
    // A new workspace: no made-up people. The marketer is "You"; the sales lead and reps are typed in at Goal.
    plan: { ...d.plan, ...quarterNow(), goal: { opps: 0, accounts: 0, budget: 0, perRep: 0 }, yes: [], no: [], fitFrom: "From your ICP", signed: {}, lead: "", salesLead: "", reps: [] }, team: [],
    plays: d.plays.map((p) => ({ ...p, cells: {}, page: undefined })),
    finds: [], setup: { step: 1, done: false, signs: [], picked: [], connected: { hubspot: false, slack: false, tag: true, linkedin: false } },
    campaigns: d.campaigns.map((c) => ({ ...c, status: "ready" as const, impressions: 0, clicks: 0, spend: 0, accountId: undefined })).filter((c) => !c.id.endsWith("ms")),
    creatives: d.creatives.filter((c) => !c.accountId), pages: d.pages.filter((p) => !p.accountId).map((p) => ({ ...p, visits: 0 })),
  };
}

/** Research before the first check (live): nothing made up. */
export const emptyResearch = (): Research => ({ goal: "", goalFrom: "", help: [], sells: [], position: { now: "–", read: "" }, howSell: [], doing: [], channels: [], ads: [], people: [] });

/** A new account made at Start ABM from an agreed candidate. Live: its real domain, no made-up people or research. */
export function startAccount(c: { name: string; domain: string; starts: Stage; owner: string; industry?: string; employees?: number; why: string; icps?: string[] }, i: number, live?: { by: string; quarter: string }): Account {
  const a = seedAccount([c.name, c.starts, 0, c.owner, 2 + (i % 3), c.why, "", "Find the buying group", c.industry ?? "Agencies", c.employees ?? 100], i + 3);
  a.history = [{ to: "target", at: new Date().toISOString(), why: "Agreed with sales", by: c.owner && c.owner !== "–" ? c.owner : "You" }, ...(c.starts !== "target" ? [{ to: c.starts, at: new Date().toISOString(), why: c.why, by: "Agent" }] : [])];
  a.findings = [{ id: `${a.id}-f0`, at: new Date().toISOString(), source: "web", title: "First research check done", detail: "9 sources", why: "" }];
  a.checks = [{ id: `${a.id}-c0`, at: new Date().toISOString(), found: 1 }];
  a.seenAt = new Date(Date.now() - DAY).toISOString(); a.notes = []; a.sales = []; a.handoff = undefined; a.deal = undefined;
  a.domain = c.domain;   // the website it was found by, so it is never proposed twice
  a.picked = { why: c.why, by: (c as { by?: string }).by ?? "" };
  if (c.icps?.length) a.icps = [...c.icps]; else delete a.icps;
  a.next = { who: "marketing", text: c.starts === "interested" ? "Win the buying group" : c.starts === "aware" ? "Show them proof" : "Warm up: thought-leadership ads" };
  if (live) {
    a.domain = c.domain; a.industry = c.industry ?? ""; a.employees = c.employees ?? 0;   // unknown stays blank, never a guess
    a.place = ""; a.latest = c.why; a.people = []; a.others = []; a.research = emptyResearch(); a.findings = []; a.checks = [];
    a.history[0] = { ...a.history[0]!, why: `Added by you to the ${live.quarter} list · agreed with sales (marked by you)${c.starts === "target" ? " · no signal yet, so it starts at Target" : ""}`, by: live.by };
    if (c.starts !== "target" && a.history[1]) a.history[1].why = `Starts at ${STAGE_LABEL[c.starts]}: ${c.why || "a visit to your site"}`;
  }
  return a;
}

const MON = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
/** The quarter a new plan is for: this one, or the next when under 6 weeks are left. */
export function quarterNow(now = new Date()) {
  const y0 = now.getFullYear(); let q = Math.floor(now.getMonth() / 3); let y = y0;
  if (new Date(y0, q * 3 + 3, 1).getTime() - now.getTime() < 42 * DAY) { q += 1; if (q > 3) { q = 0; y += 1; } }
  return { quarter: `Q${q + 1}${y !== y0 ? ` ${y}` : ""}`, from: `${MON[q * 3]} 1`, to: `${MON[q * 3 + 2]} ${new Date(y, q * 3 + 3, 0).getDate()}` };
}
/** An empty workspace (live, before the plan): nothing from the demo company. The lead is the person who opened
 * it, the sales lead is set in setup, the reps are HubSpot's owners; no finds, campaigns, creatives or pages.
 */
export function emptyFlow(lead = ""): AbmFlow {
  const z = zeroFlow();
  return {
    ...z, accounts: [], finds: [], candidates: [], campaigns: [], creatives: [], pages: [], nextList: { meeting: "" },
    plan: { ...z.plan, ...quarterNow(), yes: [], no: [], fitFrom: "From your ICP", signed: {}, lead, salesLead: "", reps: [] },
    plays: JSON.parse(JSON.stringify(z.plays).replaceAll("Ana R.", lead || "Marketing")),
    setup: { step: 1, done: false, signs: [], picked: [], connected: { hubspot: false, slack: false, tag: false, linkedin: false } },
  };
}


/** Take accounts off the ABM list. Their plays stop on the next tick ("No longer a target account"), and
 *  anything waiting for them (gifts and mail to approve, briefs and pages being asked for) is skipped. Kept for Undo. */
export function removeAccountsFrom(f: AbmFlow, ids: string[], by: string): number {
  const gone = f.accounts.filter((a) => ids.includes(a.id));
  if (!gone.length) return 0;
  f.accounts = f.accounts.filter((a) => !ids.includes(a.id));
  f.removedAccounts = [...gone.map((a) => ({ ...a, latest: `Removed by ${by}` })), ...(f.removedAccounts ?? []).filter((a) => !ids.includes(a.id))].slice(0, 200);
  for (const m of f.mail ?? []) if (ids.includes(m.accountId) && (m.status === "waiting" || m.status === "approved")) { m.status = "skipped"; m.note = "Account removed from ABM"; }
  f.asks = (f.asks ?? []).filter((k) => !ids.includes(k.accountId) || (k as { status?: string }).status === "approved");
  f.tasks = (f.tasks ?? []).map((t) => (t.accountId && ids.includes(t.accountId) && !t.done ? { ...t, done: true, note: "Account removed from ABM" } : t));
  return gone.length;
}
/** Undo a removal: back on the list where it was; its plays start again only by their own triggers. */
export function restoreAccountsTo(f: AbmFlow, ids: string[]): number {
  const back = (f.removedAccounts ?? []).filter((a) => ids.includes(a.id) && !f.accounts.some((x) => x.id === a.id));
  f.accounts = [...f.accounts, ...back];
  f.removedAccounts = (f.removedAccounts ?? []).filter((a) => !ids.includes(a.id));
  return back.length;
}
/** Pause or resume an account: a paused one stays on the list but its plays stop. */
export function pauseAccountIn(f: AbmFlow, id: string, on: boolean, by: string, why?: string): boolean {
  const a = f.accounts.find((x) => x.id === id); if (!a) return false;
  if (on) a.paused = { at: new Date().toISOString(), by, ...(why ? { why } : {}) }; else delete a.paused;
  return true;
}
