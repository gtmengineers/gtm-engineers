// Contracts for the ABM area: the response types its screens read (augmenting contracts/shape.ts) and the runtime
// list used by check:contracts, check:data and -endpoint-list.md. Every number ABM shows is a summary field.
import type { AbmWork, Account, Change, LibAd, Person, Points, Role, Signal, Stage, Tier } from "@/components/agent-abm/model";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

/** A target account with the buying-group roles still missing (the Accounts table's Missing roles column). */
export type AbmAccountRow = Account & { missingRoles: Role[] };
/** A play's results (Plays view, Results "What worked", a play's page). */
export type AbmPlayRow = { id: string; play: string; channel: string; reached: number; moved: number; spend: number; per: number };
/** One account's buying group as a card. */
export type AbmGroupRow = {
  id: string; name: string; domain: string; found: number; engaged: number; missing: number;
  rolesFound: number; rolesTotal: number; missingRoles: Role[];
  latest: { name: string; what: string } | null; verified: number; findPrice: string;
};
export type AbmWeek = { label: string; target: number; others: number };
export type AbmSpendRow = { id: string; what: string; committed: number; spent: number; left: number };
export type AbmIcp = { id: string; name: string; who: string; titles: string; tam: number; crm: number; win: string; deal: string; cycle: string; share: string; pains: string; signals: string; samples: string[] };
export type AbmCandidate = { id: string; name: string; domain: string; icp: string; fit: number; why: string; signals: string; flag?: string; agree?: string };
export type AbmOurAd = { id: string; who: string; headline: string; intro: string; pic: string; accounts: number };
export type AbmAdByAccount = { id: string; name: string; imp: number; clicks: number; spend: number; low?: boolean };
export type AbmConnection = { tool: string; line: string; state: "on" | "off" };
export type AbmNeed = { id: string; title: string; sub: string; primary: string; price?: string; go?: string };
export type AbmPlayAccount = { id: string; name: string; tier: Tier; stage: Stage; moved: boolean; spend: number };

declare module "./shape" {
  interface ViewContracts {
    "abm.home": Page<{ me: { name: string; first: string; email: string; role: string }; needs: number; running: number; profile: ProfileSpec }>;
    "abm.accounts": Page<{
      total: number; salesReady: number; opportunity: number; warmer: number;
      byTier: { tier: Tier; count: number }[]; byStage: { stage: Stage; count: number }[];
      /** Roles missing across all accounts, and at how many accounts. */
      gaps: number; gapAccounts: number;
      findPrice: string; findGapsPrice: string; findAllPrice: string;
    }, AbmAccountRow>;
    "abm.people": Page<{ total: number; byRole: { role: Role; count: number }[] }, Person>;
    "abm.willow": Page<{ total: number; picked: number; byDivision: { division: string; people: number; roles: number; picked: number; engaged: number }[] }, Person>;
    "abm.signals": Page<{ total: number }, Signal>;
    "abm.stageChanges": Page<{ total: number }, Change>;
    "abm.work": Page<{ needs: number; running: number; waiting: number; scheduled: number; done: number }, AbmWork>;
    "abm.needs": Page<{ total: number }, AbmNeed>;
    "abm.plays": Page<{ plays: number; moved: number; spend: number; cheapest: string | null }, AbmPlayRow>;
    "abm.buyingGroups": Page<{ groups: number; people: number; engaged: number; missing: number; findPrice: string }, AbmGroupRow>;
    "abm.results": Page<{ last: number; change: number; lift: number; moved: number; plays: number; salesReady: number; opportunity: number; spent: number; committed: number; signals: number; worked: AbmPlayRow[] }, AbmWeek>;
    "abm.spend": Page<{ spent: number; committed: number }, AbmSpendRow>;
    "abm.icps": Page<{ total: number }, AbmIcp>;
    "abm.candidates": Page<{ total: number; kept: number }, AbmCandidate>;
    "abm.adLibrary": Page<{ total: number }, LibAd>;
    "abm.ourAds": Page<{ total: number }, AbmOurAd>;
    "abm.adsByAccount": Page<{ total: number }, AbmAdByAccount>;
    "abm.tailored": Page<{ total: number }, { fact: string; source: string }>;
    "abm.scoring": Page<{ rules: { stage: Stage; rule: string }[]; versions: { v: string; what: string; by: string }[] }, Points>;
    "abm.connections": Page<{ total: number; on: number }, AbmConnection>;
  }
  interface ThingContracts {
    "abm.play": Page<{ play: AbmPlayRow; steps: string[]; movedShare: number; perReached: number }, AbmPlayAccount>;
    "abm.group": Page<{ account: Account; people: number; rolesFound: number; rolesTotal: number; missing: Role[]; engaged: number; verified: number; touched: number; findPrice: string }, Person>;
  }
  interface ListContracts {
    "abm.list.accounts": TablePage;
    "abm.list.people": TablePage;
    "abm.list.group": TablePage;
  }
  interface ActionContracts {
    "abm.buildAccounts": Action<{ icp?: string; limit?: number }, { jobId: string | null; say?: string }>;
    "abm.importHubspot": Action<Record<string, never>, { jobId: string | null; say?: string }>;
    "abm.uploadAccounts": Action<{ csv: string }, { added: number; skipped: number }>;
    "abm.tool.group": Action<Record<string, string>, TablePage>;
    "abm.tool.research": Action<Record<string, string>, TablePage>;
    "abm.tool.visits": Action<Record<string, string>, TablePage>;
    "abm.findBuyingGroup": Action<{ accounts?: string[] }, { found: number }>;
  }
}

export const abmContracts: AreaContracts = {
  area: "abm",
  views: {
    "abm.home": { summary: ["me", "needs", "running", "profile"], note: "ABM chat greeting, Needs-you count, agent row, profile" },
    "abm.accounts": { summary: ["total", "salesReady", "opportunity", "warmer", "byTier", "byStage", "gaps", "gapAccounts", "findPrice", "findGapsPrice", "findAllPrice"], note: "Accounts view, Accounts panel and table, tier board" },
    "abm.people": { summary: ["total", "byRole"], note: "Everyone in every buying group" },
    "abm.willow": { summary: ["total", "picked", "byDivision"], note: "The 84-person buying group (large)" },
    "abm.signals": { summary: ["total"], note: "Signals panel" },
    "abm.stageChanges": { summary: ["total"], note: "Stage changes panel" },
    "abm.work": { summary: ["needs", "running", "waiting", "scheduled", "done"], note: "ABM Work (params: variant for the demo states)" },
    "abm.needs": { summary: ["total"], note: "Needs-you rows in the chat" },
    "abm.plays": { summary: ["plays", "moved", "spend", "cheapest"], note: "Plays view and What worked" },
    "abm.buyingGroups": { summary: ["groups", "people", "engaged", "missing", "findPrice"], note: "Buying groups view" },
    "abm.results": { summary: ["last", "change", "lift", "moved", "plays", "salesReady", "opportunity", "spent", "committed", "signals", "worked"], note: "Results view (stat cards + engagement chart)" },
    "abm.spend": { summary: ["spent", "committed"], note: "Spend by channel and tier" },
    "abm.icps": { summary: ["total"], note: "ICPs for ABM" },
    "abm.candidates": { summary: ["total", "kept"], note: "Candidate accounts (params: variant)" },
    "abm.adLibrary": { summary: ["total"], note: "Ad maker library" },
    "abm.ourAds": { summary: ["total"], note: "Ads we made" },
    "abm.adsByAccount": { summary: ["total"], note: "Ads by account (company level)" },
    "abm.tailored": { summary: ["total"], note: "What a landing page tailors" },
    "abm.scoring": { summary: ["rules", "versions"], note: "Scoring & stages" },
    "abm.connections": { summary: ["total", "on"], note: "Connections ABM uses" },
  },
  things: {
    "abm.play": { summary: ["play", "steps", "movedShare", "perReached"], note: "A play's page", sample: "w1" },
    "abm.group": { summary: ["account", "people", "rolesFound", "rolesTotal", "missing", "engaged", "verified", "touched", "findPrice"], note: "A buying group's page", sample: "brightwell" },
  },
  lists: {
    "abm.list.accounts": { summary: ["name", "noun", "total", "columns"], note: "Library › Accounts (params: tier)" },
    "abm.list.people": { summary: ["name", "noun", "total", "columns"], note: "Library › People: every buying group" },
    "abm.list.group": { summary: ["name", "noun", "total", "columns"], note: "Library › People: one buying group (params: account)", sample: { account: "brightwell" } },
  },
  actions: { "abm.buildAccounts": { note: "Live: adds nothing; says to add target accounts in ABM's set-up (the list ABM reads)", sample: { limit: 25 }, price: "$0.005 a company" }, "abm.importHubspot": { note: "Live: adds nothing; says to import from HubSpot in ABM's set-up" }, "abm.uploadAccounts": { note: "Live: refused; spreadsheets go in through ABM's set-up", sample: { csv: "name,domain\nNorthwind,northwind.example" } },
    "abm.tool.group": { price: "$0.40 a person", note: "Tool: find a buying group", sample: { account: "brightwellhealth.org" } },
    "abm.tool.research": { price: "$0.12 an account", note: "Tool: account research", sample: { account: "ardentbank.com" } },
    "abm.tool.visits": { price: "$0.05 a company", note: "Tool: companies visiting your site", sample: { days: "30" } },
    "abm.findBuyingGroup": { price: "$0.40 a person", note: "Find the missing buying-group roles" },
  },
};
