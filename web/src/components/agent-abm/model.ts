import { msg } from "@/lib/i18n";
// ABM's vocabulary: the types its contracts and screens share, the stage/tier/role words and the flow catalog
// (what ABM can do; the same for every company). Company data lives in data.ts and reaches screens through the hooks.

export type Stage = "Target" | "Aware" | "Interested" | "Sales ready" | "Opportunity" | "Won";
export const STAGES: Stage[] = [msg("Target"), msg("Aware"), msg("Interested"), msg("Sales ready"), msg("Opportunity"), msg("Won")];
export type Tier = 1 | 2 | 3;
export const TIER_WORDS: Record<Tier, string> = { 1: msg("Tier 1 · 1:1"), 2: msg("Tier 2 · 1:few"), 3: msg("Tier 3 · 1:many") };

export type Account = {
  id: string; name: string; domain: string; icp: "Hospital legal teams" | "Bank procurement"; tier: Tier; owner: "Marcus" | "Priya";
  stage: Stage; score: number; week: number; people: number; engaged: number; size: string; city: string; signals: number;
  /** Flags on top of the stage. */ flag?: "Paused" | "Open deal" | "Customer"; why?: string; cluster?: string; spark: number[]; lastTouch: string; spend: number;
};

export type Role = "Champion" | "Economic buyer" | "Technical evaluator" | "User" | "Procurement";

export const ROLES: Role[] = [msg("Champion"), msg("Economic buyer"), msg("Technical evaluator"), msg("User"), msg("Procurement")];

export type Person = { id: string; name: string; title: string; role: Role; account: string; engaged?: string; touch: string; source: string; email?: "verified" | "catch-all" | "none"; division?: string; seniority?: string; picked?: boolean };

export type Signal = { id: string; type: string; account: string; text: string; date: string; source: string; strength: "Strong" | "Medium" | "Light";
  /** A find's result posted as a signal: what ran and where to open it (an ABM artifact id). */
  find?: { label: string; open: string } };

export type Change = { id: string; account: string; from: Stage; to: Stage; when: string; by: "Automatic" | "By a person" | "From HubSpot"; why: string };

export type WorkGroup = "needs" | "running" | "waiting" | "scheduled" | "done";

export type AbmWork = { id: string; group: WorkGroup; title: string; sub: string; primary?: string; price?: string; secondary?: string; who?: string; urgent?: boolean; state?: string };

export type LibAd = { id: string; company: string; format: "Image" | "Document" | "Video"; headline: string; copy: string; stage: string; look: string; days: number; ratio: "square" | "wide" | "tall" };

export type Points = { id: string; signal: string; from: string; at: "Company" | "Person"; points: number; email?: boolean; off?: string };

/* ---------------------------------------------------------------- flows (Run a flow, Flows panel, new chat) */

export type AbmFlow = { id: string; group: "Plan" | "Reach" | "People" | "Track"; name: string; ask: string; line: string; price?: string; state: string; img?: string };
export const ABM_FLOWS: AbmFlow[] = [ // data-ok: the flow catalog (product config, not company data)
  { id: "setup", group: msg("Plan"), name: msg("Set up ABM"), ask: "Set up ABM", line: msg("ICPs, target accounts, reps, website visits, then the plan"), state: "setup-1", img: "/cards/abm-plays.jpg" },
  { id: "icp", group: msg("Plan"), name: msg("Pick an ICP"), ask: "Help me define my ICP", line: msg("Patterns in your won and lost deals, TAM per ICP"), state: "icp-1" },
  { id: "accounts", group: msg("Plan"), name: msg("Pick target accounts"), ask: "Pick target accounts", line: msg("From HubSpot, a spreadsheet, or found from your ICP"), price: "$0.76", state: "accounts-1", img: "/cards/abm-accounts.jpg" },
  { id: "plan", group: msg("Plan"), name: msg("Make the plan"), ask: "Make the plan", line: msg("Goal, tiers, plays, budget, hand-off rule; then the first run"), price: msg("$18/month"), state: "plan-1", img: "/cards/abm-committee.jpg" },
  { id: "ads", group: msg("Reach"), name: msg("Make ads"), ask: "Make ads for Tier 1", line: msg("From the ad library: format, ads per cluster, audience, budget"), price: msg("$0.07 a picture"), state: "ads-1" },
  { id: "page", group: msg("Reach"), name: msg("Landing page"), ask: "Write a landing page for Brightwell", line: msg("Pick a look or start with a prompt; your AI writes"), state: "lp-1" },
  { id: "emails", group: msg("Reach"), name: msg("Rep emails and gifts"), ask: "Draft emails from Marcus to Brightwell", line: msg("One email per person; gifts on your own Goody account"), state: "emails-1" },
  { id: "group", group: msg("People"), name: msg("Buying group"), ask: "Show Brightwell's buying group", line: msg("Roles, people, gaps; emails only for the people who matter"), price: msg("$0.40 a person"), state: "bg-1" },
  { id: "handoff", group: msg("People"), name: msg("Hand an account to sales"), ask: "Hand Brightwell to sales", line: msg("Why now, who, what to say; the rep takes it or says Not now"), state: "handoff-send" },
  { id: "monday", group: msg("Track"), name: msg("Monday review"), ask: "Show me the Monday review", line: msg("What moved, spend, three next moves with prices"), state: "monday-1", img: "/cards/abm-weekly.jpg" },
  { id: "results", group: msg("Track"), name: msg("Results"), ask: "Show me ABM results", line: msg("Pipeline, opportunities, engagement, spend"), state: "results-1" },
  { id: "scoring", group: msg("Track"), name: msg("Scoring & stages"), ask: "Change the scoring", line: msg("Points, email, decay, stage rules; preview and undo"), state: "scoring-1" },
  { id: "visits", group: msg("Track"), name: msg("Website visits"), ask: "Count website visits", line: msg("Your own tool, or a company visitor tag with a cap"), state: "visits-1" },
  { id: "account", group: msg("Track"), name: msg("One account"), ask: "What's going on at Brightwell?", line: msg("Stage and why, buying group, what's running, next move"), state: "account-1" },
];
export const MAIN_FLOWS = ["setup", "accounts", "plan", "monday"];

export const money = (n: number) => `$${n.toLocaleString("en-US")}`;
