"use client";
import { t, msg } from "@/lib/i18n";
// The frame's data, read through the seam: hooks for components, peeks for code outside React (registry
// lookups, routers, labels). Every number here comes from a response's summary (contracts/frame.ts).
import { peekView, runAction, useView, type AgentDef, type BlobAgent, type ProfileSpec } from "@/components/agent-ui/kit";
import type { FrameTeam } from "@/components/agent-ui/kit";
import { isLive } from "@/lib/data/api";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { clearCompanyCaches } from "@/components/company-switcher";
import type { AgentStatus, BoardCard, Brand, Company, Conn, CustomAgent, Fact, FlowDef, Icp, Me, Person, Run, Schedule, Skill, SkillTool, Style, TeamChat, WeekRow, WorkRow } from "@/contracts/frame";

const NO_ME: Me = { name: "", first: "", email: "", role: "" };
const NO_COMPANY: Company = { name: "", site: "", pitch: "", market: "" };

/* ------------------------------------------------------------------ session */

export function useSession(): { me: Me; company: Company } { return useView("frame.session").data?.summary ?? { me: NO_ME, company: NO_COMPANY }; }
export const session = (): { me: Me; company: Company } => peekView("frame.session")?.summary ?? { me: NO_ME, company: NO_COMPANY };

/** Live only: the signed-in company, for the agents' chat scripts, which must never show the demo's Fernway on a real
 *  company. null in the demo (the scripts keep Fernway there). `site` is the bare domain ("" when we don't have it). */
export function liveCompany(): { name: string; site: string; first: string; email: string } | null {
  if (!isLive("frame.session")) return null;
  const s = peekView("frame.session")?.summary;
  return { name: s?.company.name || t("your company"), site: (s?.company.site ?? "").replace(/^https?:\/\//, "").replace(/\/.*$/, ""), first: s?.me.first ?? "", email: s?.me.email ?? "" };
}

/** A set-up part the company saved (frame.saveSetup), from the cache; null when not saved or not loaded. */
export function savedSetup<T = Record<string, unknown>>(agent: string, part: string): T | null {
  const v = peekView("frame.setup", { agent, part })?.summary;
  return v?.saved ? (v.value as T) : null;
}

/** The company pill at the bottom of every agent's sidebar, from the session: the company, who's signed in, the
 *  person's other companies (switch), Settings, Sign out. Live it switches and signs out for real; the demo keeps its
 *  switching state and sign-in page. `as` shows a teammate's email in a role preview. */
export function useTeamPill(as?: string): FrameTeam {
  const s = useView("frame.session").data?.summary;
  const name = s?.company.name ?? "";
  const live = isLive("frame.session");
  const others = (s?.groups ?? []).flatMap((g) => g.companies);
  const pick = (id: string) => {
    if (!live) return;
    void runAction("frame.switchCompany", { companyId: id }).then(() => window.location.reload(), () => { window.location.href = `/auth/local/company?next=${encodeURIComponent(window.location.pathname)}`; });
  };
  // Add a company (owner, open item 5b): made and switched to on the server, then the app opens on it, where the Chief's
  // first run sets it up like the first one.
  const add = () => {
    if (!live) return;
    void runAction("frame.addCompany", {}).then(() => { clearCompanyCaches(); window.location.assign("/agent"); }, (e: Error) => toast(t("Couldn't add a company"), { description: e?.message, status: "error" }));
  };
  return {
    // The desktop app's one person has a stand-in address (me@gtm-engineers.local): show their name, never that.
    name, email: as ?? (/@gtm-engineers\.local$/i.test(s?.me.email ?? "") ? ((s?.me as { name?: string } | undefined)?.name ?? "") : s?.me.email ?? ""), href: "#",
    initials: (name.trim()[0] ?? "").toUpperCase(),
    menu: [
      ...(others.length > 1 ? others.map((c) => ({ label: c.name, on: c.current, onSelect: c.current ? undefined : () => pick(c.id), ...(live || c.current ? {} : { settings: "workspaces:switching" }) })) : []),
      ...(live ? [{ label: t("Add a company"), onSelect: add }] : []),
      { label: t("Settings"), settings: "account" },
      // The app on this computer has one person and no password: nothing to sign out of.
      ...(live && typeof window !== "undefined" && "gtmDesktop" in window ? [] : [{ label: t("Sign out"), href: live ? "/auth/signout" : "/agent/sign-in?state=signin" }]),
    ],
  };
}

/* ------------------------------------------------------------------ work */

export function useWork() { const d = useView("frame.work").data; return { rows: d?.rows ?? [], summary: d?.summary }; }
export const allWork = (): WorkRow[] => peekView("frame.work")?.rows ?? [];
/** Workspace-wide Work counts (needs, running…): the summary, never counted in a screen. */
export const workCounts = () => peekView("frame.work")?.summary;
/** The sidebar's Work link with the one needs-you count for the whole workspace: "Work · 23". */
export const workLabel = (): string => peekView("frame.work")?.summary.label ?? t("Work");
export const useWorkLabel = (): string => useView("frame.work").data?.summary.label ?? t("Work");

/* ------------------------------------------------------------------ agents and flows */

export const agentStatus = (key: string): AgentStatus | undefined => peekView("frame.agents")?.rows.find((r) => r.key === key);
export const flowsOf = (key: string): FlowDef[] => (peekView("frame.flows")?.rows ?? []).filter((f) => f.agent === key);

/* ------------------------------------------------------------------ added agents */

export const TOOL_WORDS: Record<SkillTool, { label: string; line: string }> = {
  web: { label: msg("Search the web"), line: msg("Reads public pages and search results") },
  browser: { label: msg("Use a browser"), line: msg("Opens sites on its own computer, signed in to nothing") },
  files: { label: msg("Read and write files"), line: msg("Only the files on its own computer and ones you share") },
  connections: { label: msg("Your connections"), line: msg("HubSpot, LinkedIn, Search Console… each one asked for by name") },
};


export const FACE_SHAPES: BlobAgent[] = ["chief", "search", "abm", "outbound", "linkedin", "newsletter", "creatives", "pr", "ads"];

/** As a row in the agents list. Their tint is the nearest of ours; the face carries the picked shape and colour. */
export const customDef = (a: CustomAgent): AgentDef => ({
  id: a.id, name: a.name, tint: "sand", href: `/agent/${a.id}`, preview: "", look: a.face,
  line: a.update ? t("Update ready: version {value1}", { value1: a.update.version }) : a.does[0],
});


export function useCustomAgents(): CustomAgent[] { return useView("frame.customAgents").data?.rows ?? []; }
export const customAgents = (): CustomAgent[] => peekView("frame.customAgents")?.rows ?? [];
export const customById = (id: string) => customAgents().find((a) => a.id === id);
/** The agent already added from this skill or with this name, if any (adding it again opens that one). */
export const existingFor = (a: { name: string; skill?: { slug?: string } }) => customAgents().find((x) => (a.skill?.slug && x.skill?.slug === a.skill.slug) || x.name.trim().toLowerCase() === a.name.trim().toLowerCase());
export const addCustomAgent = (a: Omit<CustomAgent, "id" | "added">) => runAction("frame.addCustomAgent", a);
export const updateCustomAgent = (id: string, patch: Partial<CustomAgent>) => runAction("frame.updateCustomAgent", { id, patch });
export const removeCustomAgent = (id: string) => runAction("frame.removeCustomAgent", { id });

export function useSkills(): Skill[] { return useView("frame.skills").data?.rows ?? []; }
export const skills = (): Skill[] => peekView("frame.skills")?.rows ?? [];
export const skillBySlug = (slug?: string) => skills().find((s) => s.slug === slug);
export const skillFromLink = (link: string) => skills().find((s) => link.includes(s.slug)) ?? skills()[0]!;

/* ------------------------------------------------------------------ team chats */

export function useTeamChats(): TeamChat[] { return useView("frame.teamChats").data?.rows ?? []; }
export const people = (): Person[] => peekView("frame.teamChats")?.summary.people ?? [];
export const usePeople = (): Person[] => useView("frame.teamChats").data?.summary.people ?? [];
export const personOf = (id: string) => people().find((p) => p.id === id);
/** The signed-in person's id in team chats and their first name (from the session: a user id live, "sarah" in the demo). */
export const meId = (): string => peekView("frame.session")?.summary.me.id ?? "sarah";
export const meFirst = (): string => peekView("frame.session")?.summary.me.first ?? "Sarah";
export const chatById = (id: string) => peekView("frame.teamChats")?.rows.find((c) => c.id === id);

/* ------------------------------------------------------------------ profiles */

/** An agent's profile card data (Chief of staff, or an agent added from a skill). */
export const useProfile = (agent: string): ProfileSpec | undefined => useView("frame.profile", { agent }).data?.summary.profile;

/** "@Jordan", "@ABM", "@Search & AI answers": who a message mentions, by name (people by first name, agents by name or short). */
export function mentionsIn(text: string, names: { id: string; names: string[] }[]): string[] {
  const low = text.toLowerCase();
  return names.filter((n) => n.names.some((x) => low.includes(`@${x.toLowerCase()}`))).map((n) => n.id);
}
export const createChat = (c: Omit<TeamChat, "id" | "msgs">) => runAction("frame.createTeamChat", c);
export const postInChat = (chatId: string, msgs: TeamChat["msgs"], thread?: string) => runAction("frame.postInChat", { chatId, msgs, thread });
/** Ask an agent in a chat: its "thinking" message gets the answer from the data side after a moment. */
export const askInChat = (chatId: string, msgId: string, agent: string, ask: string, thread?: string, afterMs?: number) => runAction("frame.askInChat", { chatId, msgId, agent, ask, thread, afterMs });
export const updateChat = (id: string, patch: Partial<Pick<TeamChat, "name" | "goal" | "people" | "agents">>) => runAction("frame.updateChat", { id, patch });
export const approveInChat = (chatId: string, msgId: string, done: string) => runAction("frame.approveInChat", { chatId, msgId, done });
/** A Work card's button, run on the server. */
export const decideWork = (id: string, choice: "primary" | "secondary") => runAction("frame.decideWork", { id, choice });
export const markRead = (id: string) => runAction("frame.markChatRead", { id });

/* ------------------------------------------------------------------ workspace lists (one view each) */

const NO_BRAND: Brand = { colours: [], heading: "", body: "", voice: "", look: "", products: [] };
export function useCompanyData(): { BRAND: Brand; FACTS: Fact[]; STYLES: Style[]; ICPS: Icp[] } {
  const d = useView("frame.company").data;
  return { BRAND: d?.summary.brand ?? NO_BRAND, FACTS: d?.rows ?? [], STYLES: d?.summary.styles ?? [], ICPS: d?.summary.icps ?? [] };
}
export function useResultsData() {
  const d = useView("chief.results").data;
  return { HEADLINE: d?.summary.headline ?? [], HEADLINE_NO_CRM: d?.summary.headlineNoCrm ?? [], BY_WEEK: (d?.rows ?? []) as WeekRow[], SPEND: d?.summary.spend ?? { used: 0, cap: 0, rows: [] }, AGENT_CARDS: d?.summary.agentCards ?? [], WINS: d?.summary.wins ?? [], SHIPPED: d?.summary.shipped ?? "" };
}
export const useConnections = (): Conn[] => useView("frame.connections").data?.rows ?? [];
export const useSchedules = (): Schedule[] => useView("frame.scheduledJobs").data?.rows ?? [];
export const useBoard = (): BoardCard[] => useView("frame.board").data?.rows ?? [];
export const useRuns = (): Run[] => useView("frame.activity").data?.rows ?? [];
/** Activity in one response: its runs and the scheduled jobs it lists. */
export const useActivity = (): { rows: Run[]; schedules: Schedule[] } => { const d = useView("frame.activity").data; return { rows: d?.rows ?? [], schedules: d?.summary.schedules ?? [] }; };
