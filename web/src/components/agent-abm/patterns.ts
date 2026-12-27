import { msg } from "@/lib/i18n";
// ABM with the shared patterns: its Library items (target accounts by tier, buying
// groups), its tools in Flows › Tools, and every capability as a typed ask. Loaded by the frame
// (agent-frame/patterns-seed.ts) so the Library and "Did you mean" see ABM from any page.
import { addHowTo, addIntents, addLibraryItems, addTools } from "@/components/agent-ui/kit";
import "./views";
import { ABM_FLOWS } from "./model";

const go = (artifact: string) => () => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: artifact }));
/** Runs an ABM scene in the ABM chat (or opens ABM with ?run= from another page). */
const scene = (id: string, flowId?: string) => () => {
  if (window.location.pathname.startsWith("/agent/abm")) window.dispatchEvent(new CustomEvent(flowId ? "abm:flow" : "abm:go", { detail: flowId ?? id }));
  else window.location.assign(flowId ? `/agent/abm?run=${flowId}` : `/agent/abm?state=${id}`);
};

/* ------------------------------------------------------------------ 1 · Library (rows and counts from abm.list.* / abm.accounts) */

addLibraryItems([
  { id: "acc-all", kind: "Accounts", name: msg("All target accounts"), by: "ABM", rows: 0, updated: msg("Today"), list: "abm.list.accounts",
    decorate: (spec) => ({ ...spec, addMany: { noun: ["account", "accounts"], column: "name", suggestions: ["Northpine Health", "Lakeside Credit Union", "Granite Bank"] } }) },
]);

/* ------------------------------------------------------------------ 2 · Tools (each runs an ABM action; the result is a table) */
// A signed-in company's Run opens the ABM panel that does the job on its own ABM, with that panel's price shown first:
// Buying groups (Find the missing roles), Accounts (an account › Run a check now), Website visits.

addTools([
  { id: "abm.group", agent: "abm", name: msg("Find a buying group"), line: msg("Champion, economic buyer, evaluators, procurement for one account"), price: msg("$0.40 a person"), panel: "people", livePrice: msg("$0.01 a role"),
    inputs: [{ id: "account", label: msg("Account website"), initial: "brightwellhealth.org" }], action: "abm.tool.group" },
  { id: "abm.research", agent: "abm", name: msg("Account research"), line: msg("Why now: news, hires, tech and priorities, with sources"), price: msg("$0.12 an account"), panel: "accounts", livePrice: msg("$0.01 an account"),
    inputs: [{ id: "account", label: msg("Account website"), initial: "ardentbank.com" }], action: "abm.tool.research" },
  { id: "abm.visits", agent: "abm", name: msg("Companies visiting your site"), line: msg("Company-level visits from your visitor tool, last 30 days"), price: msg("$0.05 a company"), panel: "visits", livePrice: msg("On your visitor tool"),
    inputs: [{ id: "days", label: msg("Days"), options: ["30", "7", "90"] }], action: "abm.tool.visits" },
]);

/* ------------------------------------------------------------------ 8 · Typed asks (every ABM capability) */

const PHRASES: Record<string, string[]> = { // data-ok: typed-ask phrases (router config)
  setup: ["set up abm", "start abm", "connect linkedin ads"], icp: ["icp", "ideal customer", "who should we target", "won deals"],
  accounts: ["target accounts", "pick accounts", "account list", "tier the accounts", "tiers"], plan: ["make the plan", "abm plan", "budget", "goal"],
  ads: ["make ads", "linkedin ads", "ad maker", "ads for tier 1"], page: ["landing page", "page per account", "pick a look"],
  emails: ["rep emails", "gift", "direct mail"], group: ["buying group", "committee", "missing roles", "find the buying group"],
  handoff: ["hand to sales", "sales ready", "brief for the rep"], monday: ["monday review", "weekly review", "what moved"],
  results: ["abm results", "pipeline", "opportunities"], scoring: ["scoring", "stage rules", "points"], visits: ["website visits", "visitor tag", "who visited"],
  account: ["one account", "what's going on at", "account brief", "why is this account"],
};
addIntents([ // data-ok: typed asks (router config)
  ...ABM_FLOWS.map((f) => ({ id: `abm:${f.id}`, label: f.id === "results" ? "Results review" : f.name, agent: "abm", sub: "ABM", phrases: [f.name, f.ask, ...(PHRASES[f.id] ?? [])], go: scene(f.state, f.id) })),
  { id: "abm:accounts-table", label: msg("Accounts table"), agent: "abm", sub: msg("ABM · table"), phrases: ["accounts table", "open table", "all accounts"], go: scene("accounts-table") },
  { id: "abm:people", label: msg("People in every buying group"), agent: "abm", sub: msg("ABM · table"), phrases: ["people", "everyone in the buying groups", "contacts"], go: scene("bg-table") },
  { id: "abm:play-edit", label: msg("Edit a play"), agent: "abm", sub: msg("ABM · play editor"), phrases: ["edit a play", "change a play", "play steps", "play editor"], go: scene("plays-edit") },
  { id: "abm:signals", label: msg("Signals"), agent: "abm", sub: "ABM", phrases: ["signals", "intent", "what changed"], go: scene("signals") },
  { id: "abm:tool:group", label: msg("Find a buying group"), agent: "abm", sub: msg("Tool"), phrases: ["find a buying group", "who to contact at"], go: go("flows:tool:abm.group") },
  { id: "abm:tool:research", label: msg("Account research"), agent: "abm", sub: msg("Tool"), phrases: ["research an account", "why now"], go: go("flows:tool:abm.research") },
  { id: "abm:tool:visits", label: msg("Companies visiting your site"), agent: "abm", sub: msg("Tool"), phrases: ["who is visiting", "visitors"], go: go("flows:tool:abm.visits") },
  { id: "abm:lib-accounts", label: msg("Target accounts"), agent: "abm", sub: msg("Library › Accounts"), phrases: ["saved accounts", "tier 1 list", "account lists"], go: go("library:Accounts") },
  { id: "abm:lib-people", label: msg("Buying group lists"), agent: "abm", sub: msg("Library › People"), phrases: ["saved people", "buying group lists"], go: go("library:People") },
]);

// The Help chat's steps for ABM's places and tools, naming the real buttons. Flows get theirs from the
// frame (Flows › ABM › the flow, or typing its ask).
addHowTo({
  "abm:accounts-table": [msg("Open ABM, then Accounts in its panel (or Library › Accounts)."), msg("Press Expand for the full table; filter by Stage or Tier."), msg("Click an account for its page: buying group, signals, ads.")],
  "abm:people": [msg("Open ABM, then People (everyone in the buying groups)."), msg("Filter by role or account; click a person for their touches.")],
  "abm:play-edit": [msg("Open ABM, then Plays › pick a play › Edit."), msg("Pick a step on the left and change it on the right."), msg("Press Test on 5 rows, then Save as a new version.")],
  "abm:signals": [msg("Open ABM, then Signals in its panel."), msg("Filter by type (Find, Hiring, Website visit…); click one to open the account or the find.")],
  "abm:tool:group": [msg("Open Flows (the store button) › Tools › Find a buying group."), msg("Type the account's website and the roles you want."), msg("Press Run; the people land in a table you can add to the account.")],
  "abm:tool:research": [msg("Open Flows › Tools › Account research."), msg("Type the account and press Run."), msg("Why now, news and hires land in a table.")],
  "abm:tool:visits": [msg("Open Flows › Tools › Companies visiting your site."), msg("Pick the date range and press Run."), msg("Visiting companies land in a table; add the right ones as accounts.")],
  "abm:lib-accounts": [msg("Press Library in the sidebar › Accounts."), msg("Open Tier 1 accounts or All target accounts as a table.")],
  "abm:lib-people": [msg("Press Library in the sidebar › People."), msg("Open a buying group to see everyone in it.")],
});
