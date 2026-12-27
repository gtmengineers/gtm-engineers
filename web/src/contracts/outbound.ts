// Contracts for the Outbound area: the response types its screens read (augmenting contracts/shape.ts) and the runtime
// list used by check:contracts, check:data and -endpoint-list.md. One endpoint per panel or view: opening a
// panel reads one response; every number on it is a summary field (one source per number).
import type { RecipeStep } from "@/components/agent-ui/kit/patterns/recipe";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

/* ------------------------------------------------------------------ records */

export type ObFlowGroup = "Find" | "Work the list" | "Write & send" | "Answer" | "Track" | "Set up";
export type ObFlow = { id: string; name: string; line: string; group: ObFlowGroup; price?: string; ask: string; steps: { name: string; price?: string }[]; pic?: string; admin?: boolean };
export type StartCard = { id: string; pic: string; title: string; line: string };
export type MoreStart = { pic: string; title: string; line: string; flow: string };
export type Icp = { id: string; name: string; titles: string; industry: string; size: string; where: string; count: string };

export type EmailState = "verified" | "risky" | "none" | "finding" | "notrun" | "hold";
export type Fit = "Keep" | "Unsure" | "Drop";
export type Lead = {
  id: string; name: string; title: string; company: string; domain: string; employees: number; city: string;
  email: string; emailState: EmailState; emailFrom?: string; fit: Fit; fitWhy: string; tech: string; techState: "found" | "none" | "running" | "notrun" | "error";
  firstLine: string; lineState: "done" | "ai" | "writing" | "notrun" | "hold"; hiring: string; segment: string; linkedin: boolean;
};
export type ListRow = { id: string; name: string; rows: number; cols: number; lastRun: string; spent: string; icp?: string; schedule?: string; owner?: string; folder?: string; from?: string; locked?: boolean };
export type WaterfallStep = { tool: string; price: string; hit: number; found: number };
export type Template = { id: string; name: string; asks: string; trigger: string; needs: string; price: string; group: "Find accounts" | "Signals" | "Engagers" | "Inbound & CRM" | "Custom"; pic: string };
export type MyPlay = { id: string; name: string; when: string; last: string; found: number; review: number; status: "Live" | "Paused" | "Draft" | "Needs a tool" | "Failed"; version: string; icp?: string; tpl: string };
export type PlayStep = { name: string; tool: string; price?: string };
export type Draft = { id: string; to: string; company: string; subject: string; first: string; body: string; checks: string[]; state: "ready" | "red" | "approved" | "skipped" | "writing" | "ai" };
export type Reply = { id: string; name: string; company: string; intent: "Interested" | "Meeting" | "More info" | "Not now" | "Wrong person" | "No" | "Out of office"; age: string; late?: boolean; text: string; draft: string; owner?: string };
export type Meeting = { id: string; who: string; company: string; when: string; via: string; reminders: string; owner: string };
export type PastMeeting = { id: string; who: string; company: string; when: string; result: string };
export type SegmentResult = { name: string; sent: number; reply: string; pos: number; ppl: number; meet: number; paused?: string };
export type OfferResult = { name: string; sent: number; reply: string; pos: number; /** People emailed per positive reply. */ ppl?: number };
export type WeekResult = { w: string; sent: number; rep: number };
export type Mailbox = { id: string; who: string; status: string; warm: string; cap: string; ramp: string };
export type DomainCheck = { d: string; mx: boolean; spf: boolean; dkim: boolean; dmarc: boolean; redirect: boolean };
export type Account = { id: string; company: string; domain: string; icp: string; people: number; stage: string; fit: Fit; last: string; customer: boolean };
export type SavedColumn = { id: string; name: string; used: string; updated: string; state: "Live" | "Draft"; cost: string };
export type Recipe = { id: string; name: string; used: string; state: "Live" | "Draft"; cost: string };
export type ObWork = { id: string; group: "needs" | "running" | "waiting" | "scheduled" | "done"; title: string; meta: string; price?: string; action?: string; open?: string; controls?: boolean };
export type PlanSource = { name: string; use: string; price: string; state?: "pulled" | "off" | "failed"; rows?: string };
export type ListSource = { name: string; when: string; on: boolean };
export type OpsClient = { name: string; wallet: string; plays: number; hold: number; failing: number };
export type OpsRequest = { name: string; who: string; state: string; since: string };

/** A campaign card (Campaigns view): the numbers its card and page show. */
export type CampaignRow = {
  id: "carriers-q1" | "legal-q1" | "hiring"; name: string; sub: string; on: boolean; art: string;
  emailed: number; positive: number; waiting: number;
  // Carriers Q1
  replyRate?: string; held?: number; booked?: number; versions?: { name: string; reply: string }[];
  // Legal ops Q1
  drafts?: number; ready?: number; red?: number; listPeople?: number;
  // Hiring-signal play
  last?: string; review?: number; listName?: string;
};

/* ------------------------------------------------------------------ responses */

export type ObFlowsView = Page<{ total: number; startCards: StartCard[]; moreStart: MoreStart[] }, ObFlow>;
export type ObWorkView = Page<{ total: number; needs: number; running: number; waiting: number; scheduled: number; done: number; /** The first lists, for Work's Lists group. */ lists: ListRow[] }, ObWork>;
export type ObListsView = Page<{ lists: number; people: number; kept: number; folders: { name: string; lists: number }[] }, ListRow>;
export type ObCampaignsView = Page<{ campaigns: number; emailed: number; positive: number; waiting: number }, CampaignRow>;
export type ObFindView = Page<{ shown: number }, Lead>;
export type ObPlanView = Page<{ sources: number }, PlanSource>;
export type ObIcpsView = Page<{ total: number }, Icp>;
export type ObPlaysView = Page<{ live: number; templates: Template[]; groups: string[] }, MyPlay>;
export type ObPlayView = Page<{ steps: PlayStep[] }, Lead>;
export type ObSavedView = Page<{ recipes: Recipe[]; test: Lead[] }, SavedColumn>;
export type ObCampaignPlanView = Page<{ name: string; steps: RecipeStep[]; versions: { id: string; label: string; when: string; by: string }[] }>;
export type ObDraftsView = Page<{ total: number; ready: number; red: number }, Draft>;
export type ObRepliesView = Page<{ total: number; interested: number; firstInterested: { name: string; age: string } | null; moreInfo: number; /** The "huge inbox" demo state: 24 of 200 to answer. */ huge: Reply[] | null }, Reply>;
export type ObMeetingsView = Page<{ rate: string; held: number; booked: number; past: PastMeeting[] }, Meeting>;
export type ObResultsView = Page<{
  fix: { title: string; line: string; action: string };
  /** The label/value rows of the results panel ("Emailed", "640"): last 30 days, last 7 days, and the "good week" demo state. */
  stats: [string, string][]; weekStats: [string, string][]; goodStats: [string, string][];
  sent: number; replies: number; replyRate: string; positive: number; meetings: number; peoplePerLead: string; upcomingMeetings: number;
  sentChange: number; replyRateChange: number; lastWeekReplies: number;
  weeks: WeekResult[]; cumulativeSent: number[]; weeklyReplyRate: number[];
  byOffer: OfferResult[]; byCampaign: OfferResult[];
}, SegmentResult>;
export type ObSendingView = Page<{ mailboxes: number; domains: DomainCheck[] }, Mailbox>;
export type ObRecordsView = Page<{ accounts: number; people: Lead[] }, Account>;
export type ObRecordThing = Page<{ person: Lead }>;
export type ObColumnsView = Page<{ order: string }, WaterfallStep>;
export type ObOpsView = Page<{ requests: OpsRequest[] }, OpsClient>;
export type ObProfileView = Page<ProfileSpec>;
/** The list table: its columns (with waterfall coverage), rows in their cell states, scheduled sources. */
export type ObLeadsList = Page<{ total: number; columns: TCol[]; sources: ListSource[] }, TRow>;
export type ObCampaignThing = Page<{ campaign: CampaignRow; people: Lead[]; drafts: Draft[]; replies: Reply[]; upcoming: Meeting[]; weeks: WeekResult[]; byCampaign: OfferResult[]; found: Lead[]; toReview: Draft[]; play?: MyPlay; list?: ListRow }>;

type ToolRun = Action<Record<string, string>, TablePage>;

declare module "./shape" {
  interface ViewContracts {
    "outbound.flows": ObFlowsView;
    "outbound.work": ObWorkView;
    "outbound.lists": ObListsView;
    "outbound.campaigns": ObCampaignsView;
    "outbound.find": ObFindView;
    "outbound.plan": ObPlanView;
    "outbound.icps": ObIcpsView;
    "outbound.plays": ObPlaysView;
    "outbound.play": ObPlayView;
    "outbound.saved": ObSavedView;
    "outbound.campaignPlan": ObCampaignPlanView;
    "outbound.drafts": ObDraftsView;
    "outbound.replies": ObRepliesView;
    "outbound.meetings": ObMeetingsView;
    "outbound.results": ObResultsView;
    "outbound.sending": ObSendingView;
    "outbound.records": ObRecordsView;
    "outbound.columns": ObColumnsView;
    "outbound.ops": ObOpsView;
    "outbound.profile": ObProfileView;
  }
  interface ThingContracts {
    "outbound.campaign": ObCampaignThing;
    "outbound.person": ObRecordThing;
  }
  interface ListContracts {
    "outbound.leads": ObLeadsList;
    "outbound.list": TablePage;
    "outbound.accountsTable": TablePage;
    "outbound.people": TablePage;
    "outbound.savedColumn": TablePage;
    "outbound.recipe": TablePage;
  }
  interface ActionContracts {
    "outbound.findLeads": Action<{ icp?: string; mode?: "people" | "companies"; limit?: number }, { jobId: string | null }>;
    "outbound.saveFound": Action<{ name: string }, { ok: true; listId: string; rows: number }>;
    "outbound.tool.people": ToolRun;
    "outbound.tool.email": ToolRun;
    "outbound.tool.company": ToolRun;
    "outbound.tool.tech": ToolRun;
    "outbound.tool.hiring": ToolRun;
    "outbound.tool.research": ToolRun;
    "outbound.tool.engagers": ToolRun;
    "outbound.tool.maps": ToolRun;
    "outbound.tool.lookalikes": ToolRun;
    /** Find and verify work emails (the waterfall) for these people, or every one without a verified email. */
    "outbound.enrich": Action<{ ids?: string[] }, { jobId: string | null }>;
    /** Review 2: approve drafts (these, or every ready one). */
    "outbound.approveDrafts": Action<{ ids?: string[] }, { approved: number }>;
    /** Send the approved drafts through the company's Instantly. */
    "outbound.send": Action<{ campaign?: string }, { jobId: string | null }>;
    /** Check Instantly for new replies now (it also runs on a schedule). */
    "outbound.pollReplies": Action<Record<string, never>, { jobId: string | null }>;
    /** The campaign editor: save the plan as a new version (its steps' fields), and approve it (review 1). */
    "outbound.saveCampaignPlan": Action<{ steps: import("@/components/agent-ui/kit/patterns/recipe").RecipeStep[] }, { ok: true; version: string }>;
    "outbound.approveCampaignPlan": Action<Record<string, never>, { ok: true }>;
  }
}

export const outboundContracts: AreaContracts = {
  area: "outbound",
  views: {
    "outbound.flows": { summary: ["total", "startCards", "moreStart"], note: "Flows catalog, start cards, chat flow lookup" },
    "outbound.work": { summary: ["total", "needs", "running", "waiting", "scheduled", "done", "lists"], note: "Work panel, Needs you card, sidebar needs count" },
    "outbound.lists": { summary: ["lists", "people", "kept", "folders"], note: "Lists view and panel" },
    "outbound.campaigns": { summary: ["campaigns", "emailed", "positive", "waiting"], note: "Campaigns view (cards)" },
    "outbound.find": { summary: ["shown"], note: "Find leads panel: matches preview" },
    "outbound.plan": { summary: ["sources"], note: "List plan: where they're listed" },
    "outbound.icps": { summary: ["total"], note: "ICPs panel" },
    "outbound.plays": { summary: ["live", "templates", "groups"], note: "Plays panel" },
    "outbound.play": { summary: ["steps"], note: "A play: steps and test rows" },
    "outbound.saved": { summary: ["recipes", "test"], note: "Saved AI columns" },
    "outbound.campaignPlan": { summary: ["name", "steps", "versions"], note: "Campaign editor (review 1)" },
    "outbound.drafts": { summary: ["total", "ready", "red"], note: "Drafts (review 2)" },
    "outbound.replies": { summary: ["total", "interested", "firstInterested", "moreInfo", "huge"], note: "Replies view and panel" },
    "outbound.meetings": { summary: ["rate", "held", "booked", "past"], note: "Meetings panel" },
    "outbound.results": { summary: ["fix", "stats", "weekStats", "goodStats", "sent", "replies", "replyRate", "positive", "meetings", "peoplePerLead", "upcomingMeetings", "sentChange", "replyRateChange", "lastWeekReplies", "weeks", "cumulativeSent", "weeklyReplyRate", "byOffer", "byCampaign"], note: "Results view and panel" },
    "outbound.sending": { summary: ["mailboxes", "domains"], note: "Sending health" },
    "outbound.records": { summary: ["accounts", "people"], note: "Accounts & People" },
    "outbound.columns": { summary: ["order"], note: "Email finding order (waterfall)" },
    "outbound.ops": { summary: ["requests"], note: "Operators (our team)" },
    "outbound.profile": { summary: ["job", "budget", "onOwn", "asks", "never", "skills", "tools", "schedules", "settings", "alerts"], note: "Outbound's profile" },
  },
  things: {
    "outbound.campaign": { summary: ["campaign", "people", "drafts", "replies", "upcoming", "weeks", "byCampaign", "found", "toReview", "play", "list"], note: "A campaign's page", sample: "carriers-q1" },
    "outbound.person": { summary: ["person"], note: "A person's record", sample: "p1" },
  },
  lists: {
    "outbound.leads": { summary: ["total", "columns", "sources"], note: "A lead list's table (Keep/Skip on phone)" },
    "outbound.list": { summary: ["name", "noun", "total", "columns"], note: "Library › Lists item", sample: { id: "legal-q1" } },
    "outbound.accountsTable": { summary: ["name", "noun", "total", "columns"], note: "Library › Accounts" },
    "outbound.people": { summary: ["name", "noun", "total", "columns"], note: "Library › People" },
    "outbound.savedColumn": { summary: ["name", "noun", "total", "columns"], note: "Library › AI columns (saved column)", sample: { id: "s1" } },
    "outbound.recipe": { summary: ["name", "noun", "total", "columns"], note: "Library › AI columns (recipe)", sample: { id: "rc1" } },
  },
  actions: { "outbound.findLeads": { note: "Find people (or companies) for a saved ICP: a job; they show in Find leads", sample: { mode: "people", limit: 25 }, price: "$0.01 a person" }, "outbound.saveFound": { note: "Save the last Find leads results as a new list", sample: { name: "Clinic owners Dec" } },
    "outbound.enrich": { price: "$0.03 a found email", note: "Find and verify work emails (the waterfall)" },
    "outbound.approveDrafts": { note: "Approve drafts (review 2)" },
    "outbound.send": { note: "Send the approved drafts through your Instantly" },
    "outbound.pollReplies": { note: "Check Instantly for new replies" },
    "outbound.saveCampaignPlan": { note: "Save the campaign plan as a new version" },
    "outbound.approveCampaignPlan": { note: "Approve the campaign plan (review 1)" },
    "outbound.tool.people": { price: "$0.03 a found email", note: "Tool: find people at a company" },
    "outbound.tool.email": { price: "$0.03 a found email", note: "Tool: find a work email" },
    "outbound.tool.company": { price: "$0.002 a company", note: "Tool: company details" },
    "outbound.tool.tech": { price: "$0.04 a company", note: "Tool: tech stack" },
    "outbound.tool.hiring": { price: "$0.04 a company", note: "Tool: companies hiring" },
    "outbound.tool.research": { price: "$0.006 a question", note: "Tool: web research" },
    "outbound.tool.engagers": { price: "$0.002 a person", note: "Tool: LinkedIn post engagers" },
    "outbound.tool.maps": { price: "$0.002 a city", note: "Tool: local businesses" },
    "outbound.tool.lookalikes": { price: "$0.01 a company", note: "Tool: lookalike companies" },
  },
};
