// Types and fixed values for ABM; lib/abm.tsx re-exports the public ones.
import type { Channel, ExitOutcome, PlanTouch, TemplateKey, TouchStatus } from "../abm-program";

// ---- types -------------------------------------------------------------------------------------------------------
export type Tier = 1 | 2 | 3;
export type Stage = "unknown" | "aware" | "engaged" | "opportunity";
export type Role = "Champion" | "Economic buyer" | "Technical" | "Legal / procurement" | "User";
export type SignalKind = "visit" | "form" | "ad" | "email" | "hiring" | "funding" | "job";
export type Account = {
  id: string; name: string; domain: string; industry: string; employees: number; country?: string;
  source: "fit" | "closed-lost" | "open-deal" | "net-new" | "customer" | "competitor"; fit: number; why: string;
  tier?: Tier; owner: string; pickedAt?: string; lastActivity: string; researchAt?: string;
  openDeal?: { amount: number; stage: string; since: string };
};
/** A buying-committee member. `id` is the Outbound person record's id. */
export type Person = { id: string; accountId: string; name: string; title: string; role?: Role; email: string; emailStatus?: string; pastChampion?: string; replied?: string; connected?: boolean; dnc?: boolean; left?: boolean };
export type Signal = { id: string; accountId: string; personId?: string; kind: SignalKind; text: string; at: string; page?: string; high?: boolean };
export type PlayKind = "pricing" | "champion" | "multi" | "ads";
export type Play = { id: string; kind: PlayKind; on: boolean; name: string; trigger: string; audience: string; persona: string; action: string };
export type Run = { id: string; playId: string; accountId: string; personId?: string; status: "drafted" | "task" | "sent" | "skipped" | "stopped"; note: string; at: string };
export type Draft = {
  id: string; playId?: string; programId?: string; touchId?: string; accountId: string; personId: string; kind: "pricing" | "champion" | "multi" | "program";
  subject: string; body: string; state: "writing" | "waiting_claude" | "review" | "sent" | "skipped"; createdAt: string; sentAt?: string; skipped?: string; brief?: string;
};
export type Task = { id: string; playId?: string; programId?: string; touchId?: string; accountId: string; personId?: string; kind: "connect" | Channel; text: string; createdAt: string; due?: string; owner?: string; done?: string };
export type PageVersion = {
  id: string; scope: "account" | "industry" | "tier"; key: string; label: string;
  h1: string; sub: string; logos: string[]; proof: string; cta: string;
  state: "writing" | "waiting_claude" | "review" | "live" | "paused"; views: number; clicks: number; updatedAt: string;
};
export type Campaign = {
  id: string; tier: Tier; name: string; companies: string[]; titles: string[]; seniority: string[];
  /** Per tier, 1:1 (one account, 300+ members) or a 1:few cluster ("Tier N · <industry>"). */
  kind?: "tier" | "one" | "cluster"; cluster?: string;
  creative?: { kind: "creative"; id: string; label: string } | { kind: "tla"; postId: string; label: string } | { kind: "headline"; label: string; accountId?: string };
  daily: number; cap: number; state: "draft" | "approved" | "live" | "paused"; launchedAt?: string;
  results: { accountId: string; impressions: number; clicks: number; engaged: boolean }[]; spend: number;
};
export type Visitor = { id: string; name: string; domain: string; industry: string; employees: number; confidence: number; pages: string[]; visits: number; lastSeen: string };
export type Touch = PlanTouch & { id: string; due: string; status: TouchStatus; draftId?: string; taskId?: string; note?: string; edited?: boolean };
export type Program = {
  id: string; accountId: string; template: TemplateKey; state: "writing" | "draft" | "approved" | "paused" | "ended";
  goal: string; pain: string; exit: string[]; weeks: number; owner: string; startAt: string; createdAt: string; approvedAt?: string; endedAt?: string;
  outcome?: ExitOutcome; touches: Touch[]; checkDone?: boolean;
};
export type WeightKey = "highIntent" | "visit" | "form" | "ad" | "email" | "hiring" | "funding" | "job";
export type AbmSettings = {
  tier1Max: number; listMin: number; listMax: number; weeklyCap: number; reentryDays: number; threshold: number;
  weights: Record<WeightKey, number>; owners: string[]; guard: { customers: boolean; openDeals: boolean; competitors: boolean };
  consentElsewhere: "on" | "ask"; linkedin: { account: string; at: string } | null; pageUrl: string; columns: string[];
};
export type Provider = { name: string; via: "api" | "mcp"; at: string };
/** A background job the tick runs when it's due (lib/abm/jobs.ts). */
export type Job = { kind: "draft" | "page" | "check" | "plan" | "research" | "asset"; id?: string; accountId?: string; due: number };
/** The rep's one-pager and business case: drafted on their Claude, approved, downloaded. Blocks match lib/markdown. */
export type AssetKind = "onepager" | "business_case";
export type Asset = { id: string; accountId: string; kind: AssetKind; title: string; blocks: { id: string; kind: "h1" | "h2" | "p" | "list"; text: string; source?: string }[];
  state: "writing" | "waiting_claude" | "review" | "approved"; competitorOk?: boolean; updatedAt: string };
export type AbmState = {
  accounts: Account[]; people: Person[]; signals: Signal[]; plays: Play[]; runs: Run[]; drafts: Draft[]; tasks: Task[];
  pages: PageVersion[]; campaigns: Campaign[]; visitors: Visitor[]; programs: Program[]; assets: Asset[];
  tag: { siteKey: string; site: string; seenAt?: string; checking?: boolean; provider: Provider | null };
  settings: AbmSettings; jobs: Job[];
  /** The Outbound workspace the demo was laid over; a different one (a fresh database) lays it again. */
  seed?: string;
};

export const STAGES: Stage[] = ["unknown", "aware", "engaged", "opportunity"];
export const STAGE_LABEL: Record<Stage, string> = { unknown: "Unknown", aware: "Aware", engaged: "Engaged", opportunity: "Opportunity" };
export const KIND_LABEL: Record<SignalKind, string> = { visit: "Visits", form: "Forms", ad: "Ads", email: "Emails", hiring: "Hiring", funding: "Funding", job: "Job changes" };
export const WEIGHT_LABEL: Record<WeightKey, string> = { highIntent: "Pricing or demo visit", visit: "Other page visit", form: "Form filled", ad: "Ad click or like", email: "Email reply or click", hiring: "Hiring for the role", funding: "Funding", job: "Champion changed jobs" };
export const MIN_AUDIENCE = 300;
export const MAX_COMPANIES = 200;
export const MIN_DAILY = 10;
export const SENIORITY = ["Manager", "Director", "VP", "CXO", "Owner"];
