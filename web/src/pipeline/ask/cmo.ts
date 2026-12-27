// Types only, from pipeline/ask/cmo (the server code stays on the Rust server). Made by scripts/extract-types.mjs.
import type { FactSection } from "../wh/facts";

/** `output`: real things that went out (pages live, posts made, emails sent, issues sent). Plans and drafts don't count. */
export type AgentLine = { agent: string; unlocked: boolean; setUp: boolean; facts: string[]; output?: number };

/** `ready`: enough real activity for a monthly review.
 *  `company`: what we know about the company, for the CMO's greeting. Both are absent on older saved reads. */
export type CmoNumbers = { agents: AgentLine[]; credits: { used: number; left: number; byAgent: Record<string, number> }; runs: number; yes: string[]; searchBets: string[];
  ready?: boolean; company?: { name: string; site: string; sells: string[]; buyers: string };
  /** Exact numbers from the warehouse (CRM, Search Console, LinkedIn Ads). Absent on older reads. */
  data?: FactSection[] };

export type CmoRead = {
  byAgent: { agent: string; working: string; notWorking: string; next: string }[];
  effort: { title: string; why: string }[];
  bet: { name: string; lanes: { agent: string; move: string }[] };
  notNow: string;
};
