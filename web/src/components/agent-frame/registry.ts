import { t, tx, msg } from "@/lib/i18n";
// One registry of agents and their flows (Phase A, phase-a/frame/flows.md §0). The agents list, Work, the Flows panel,
// the profile and Chief of staff's "start another agent's flow" all read from here, so a new agent plugs in by adding
// one entry. Each agent's full flow list and demo status come from that agent's own data (sources.ts); Phase B reads
// them from each agent's store. Flows are read lazily (getters), so agent modules that import the frame never see a
// half-built registry.
import type { AgentDef, BlobAgent, Tint } from "@/components/agent-ui/kit";
import type { FlowDef as FlowDefContract } from "@/contracts/frame";
import { agentStatus, flowsOf } from "./frame-api";
import { walletOn } from "@/lib/mode";

export type AgentKey = BlobAgent;
/** A flow's group as its agent names it ("Write", "Plan", "Work the list"…). */
export type FlowGroup = string;
export type FlowDef = FlowDefContract;

export type AgentEntry = {
  key: AgentKey;
  name: string;
  short?: string;
  tint: Tint;
  href: string;
  /** What it does, in three short lines (profile, locked agents, Add an agent). */
  does: string[];
  /** What starting costs, said once (F1 Meet your team). */
  start: string;
  /** The store's id for the same agent (lib/types AgentId / WaitAgent), when it differs. */
  storeId?: string;
  /** The agents list status (frame.agents): what it waits on, its last line, off. */
  demo: Pick<AgentDef, "needs" | "running" | "stopped" | "waiting" | "last" | "off">;
  /** Its flows (frame.flows). */
  flows: FlowDef[];
  /** Chief of staff's own flows, defined here (the catalog the demo serves as frame.flows). */
  chiefFlows?: FlowDef[];
};

const f = (agent: AgentKey, id: string, group: FlowGroup, name: string, line: string, steps: FlowDef["steps"], ask?: string): FlowDef => {
  const paid = steps.map((s) => s.price).filter(Boolean);
  return { id: `${agent}.${id}`, agent, name, line, group, steps, price: paid[0], ask: ask ?? name };
};

/** An agent's list status without its counts (the counts are added by frameAgents). */
function status(k: AgentKey): AgentEntry["demo"] {
  return agentStatus(k)?.own ?? {};
}

const NOT_PLAYS = new Set(["chief.invite", "chief.connect", "chief.spend"]);

export const AGENTS: AgentEntry[] = [
  {
    key: "chief", name: msg("Chief of staff"), short: msg("Chief"), tint: "sand", href: "/agent/chief",
    does: [msg("Sees every agent's work and what needs you"), msg("Writes the Monday review with 3 moves"), msg("Starts any agent's flow, each paid step priced")],
    start: msg("Free (writes on your AI)"),
    get demo() { return status("chief"); },
    // Plays are work an agent does; inviting someone, connecting a tool and the spend ledger are settings and stay out
    // of Plays. They're still in Settings and answer when typed.
    get flows() { return flowsOf("chief").filter((x) => !NOT_PLAYS.has(x.id)); },
    chiefFlows: [
      f("chief", "review", msg("Review"), msg("Weekly review"), msg("3 moves and 1 bet, every Monday"), [{ name: msg("Read every agent's week") }, { name: msg("Your AI writes the review") }, { name: msg("You back a move") }], msg("Write this week's review")),
      f("chief", "results", msg("Track"), msg("How are we doing?"), msg("Pipeline, meetings, won, cost per opportunity"), [{ name: msg("Read results") }], msg("How are we doing?")),
      f("chief", "spend", msg("Track"), msg("What did we spend?"), walletOn() ? msg("Wallet, team budgets, runs") : msg("Team budgets, runs"), [{ name: msg("Read the ledger") }], msg("What did we spend?")),
      f("chief", "board", msg("Review"), msg("Plan on the board"), msg("Ideas → Planned → In progress → Your turn → Live"), [{ name: msg("Open the board") }], msg("Open the board")),
      f("chief", "invite", msg("Set up"), msg("Invite a teammate"), msg("Email, role, what they can approve"), [{ name: msg("Email and role") }, { name: msg("They join") }], msg("Invite a teammate")),
      f("chief", "connect", msg("Set up"), msg("Connect a tool"), msg("CRM, Search Console, LinkedIn, your AI…"), [{ name: msg("Sign in or paste a key") }], msg("Connect a tool")),
      // Ready-made plans: the Chief asks its questions, adapts the plan and shows one plan card.
      f("chief", "content_system", msg("Build"), msg("Build a content system"), msg("Keywords, articles, LinkedIn posts and the newsletter, on repeat"), [{ name: msg("A few questions") }, { name: msg("One plan to approve") }, { name: msg("Runs on repeat") }], msg("Build a content system")),
      f("chief", "video_system", msg("Build"), msg("Build a video system"), msg("A video style and scripts once, then a new clip and its post each run"), [{ name: msg("A few questions") }, { name: msg("One plan to approve") }, { name: msg("Runs on repeat") }], msg("Build a video system")),
      f("chief", "tool", msg("Find"), msg("Run a data tool"), msg("One-off lookups with their price"), [{ name: msg("Fill the form") }, { name: msg("Run"), price: msg("From $0.02") }], msg("Run a data tool")),
    ],
  },
  {
    key: "search", name: msg("Search & AI answers"), short: msg("Search"), tint: "sky", href: "/agent/search", storeId: "search",
    does: [msg("Plans keywords and writes pages with your AI"), msg("Checks rankings and AI answers every week"), msg("Refreshes pages that lose clicks")],
    start: msg("From $0.20 a plan"),
    get demo() { return status("search"); },
    get flows() { return flowsOf("search"); },
  },
  {
    key: "abm", name: "ABM", tint: "blue", href: "/agent/abm", storeId: "abm",
    does: [msg("Scores target accounts on real signals"), msg("Runs ads, pages and plays per stage"), msg("Hands hot accounts to sales with the why")],
    start: msg("From $0.40 an account list"),
    get demo() { return status("abm"); },
    get flows() { return flowsOf("abm"); },
  },
  {
    key: "outbound", name: msg("Outbound"), tint: "purple", href: "/agent/outbound", storeId: "outbound",
    does: [msg("Builds lists from your ICP"), msg("Writes email sequences with your AI"), msg("Sends only after you approve")],
    start: msg("From $0.10 a contact"),
    get demo() { return status("outbound"); },
    get flows() { return flowsOf("outbound"); },
  },
  {
    key: "linkedin", name: "LinkedIn", tint: "pink", href: "/agent/linkedin", storeId: "social",
    does: [msg("Plans and writes your posts"), msg("Makes carousels in your style"), msg("Posts after you approve")],
    start: msg("Free to start"),
    get demo() { return status("linkedin"); },
    get flows() { return flowsOf("linkedin"); },
  },
  {
    key: "newsletter", name: msg("Newsletter"), tint: "teal", href: "/agent/newsletter", storeId: "newsletter",
    does: [msg("Plans each issue from what you shipped"), msg("Your AI writes, you approve"), msg("Sends through your own tool")],
    start: msg("Free to start"),
    get demo() { return status("newsletter"); },
    get flows() { return flowsOf("newsletter"); },
  },
  {
    key: "creatives", name: msg("Creatives"), tint: "yellow", href: "/agent/creatives", storeId: "creatives",
    does: [msg("Makes ads, infographics and carousels"), msg("Starts from 1,000+ real B2B ads"), msg("Keeps your saved style")],
    start: msg("From $0.06 a picture"),
    get demo() { return status("creatives"); },
    get flows() { return flowsOf("creatives"); },
  },
  {
    key: "pr", name: msg("PR & Media"), tint: "indigo", href: "/agent/pr", storeId: "pr",
    does: [msg("Finds journalists who cover your space"), msg("Your AI writes pitches"), msg("Tracks replies and coverage")],
    start: msg("From $0.05 a contact"),
    get demo() { return status("pr"); },
    get flows() { return flowsOf("pr"); },
  },
  {
    key: "ads", name: msg("Ads"), tint: "peach", href: "/agent/ads", storeId: "ads",
    does: [msg("Drafts Google Ads campaigns"), msg("Plans keywords with Keyword Planner"), msg("Never spends without your yes")],
    start: msg("Free to draft"),
    get demo() { return status("ads"); },
    get flows() { return flowsOf("ads"); },
  },
];

export const agentOf = (key: string): AgentEntry | undefined => AGENTS.find((a) => a.key === key);
/** Plays whose catalogue name is the demo company's ("Review issue #8"): a real company sees a name of its own. */
const LIVE_NAMES: Record<string, string> = { "newsletter.review": msg("Review the latest issue") };
/** A play's name as a company sees it (`live`: a real company). */
export const flowName = (f: FlowDef, live: boolean): string => (live && LIVE_NAMES[f.id]) || f.name;
export const allFlows = (): FlowDef[] => AGENTS.flatMap((a) => a.flows);
export const flowById = (id: string) => allFlows().find((x) => x.id === id);

/** The agents list rows. `over` replaces a row's status (Search passes its live counts). Needs-you, running and the
 *  row's line come from frame.agents (one source: each agent's Work). */
export function frameAgents(over: Partial<Record<AgentKey, Partial<AgentDef>>> = {}, demo = true): AgentDef[] {
  return AGENTS.map((a) => {
    const st = demo ? agentStatus(a.key) : undefined;
    return {
      id: a.key, name: a.name, short: a.short, tint: a.tint, href: a.href, preview: "",
      workHref: `${a.href}?open=work`,
      ...(st ? { stopped: st.stopped, waiting: st.waiting, last: st.last, off: st.off } : {}),
      ...(st && !st.off ? { needs: st.needs, running: st.running, line: st.line } : {}),
      ...(over[a.key] ?? {}),
    };
  });
}

/** A new, empty chat's two lines: "<Agent>. What should we work on?" + what it does, for the kit's EmptyChat. */
export function emptyFor(key: string): { title: string; line?: string } {
  const a = agentOf(key);
  return a ? { title: t("{value1}. What should we work on?", { value1: tx(a.name) }), line: `${tx(a.does[0] ?? "")}.` } : { title: t("What should we work on?") };
}
