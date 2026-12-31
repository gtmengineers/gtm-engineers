"use client";

import "./kit.css";

import {
  RiAddLine,
  RiArrowDownSLine as RiChevronDown,
  RiCloseLine as RiUnpin,
  RiPushpinFill,
  RiPushpinLine,
  RiHammerLine,
  RiFileTextLine,
  RiDatabase2Line, RiBookShelfLine, RiPlugLine,
  RiCalendarScheduleLine,
  RiArrowLeftSLine,
  RiChat3Line,
  RiCloseLine,
  RiCollapseDiagonalLine,
  RiExpandDiagonalLine,

  RiSearchLine,
  RiSettings4Line,
  RiStore2Line,
  RiArrowDownSLine,
  RiUserAddLine,
  RiGroupLine,
  RiBookOpenLine,
  RiMoreLine,
  RiLayoutLine} from "@remixicon/react";
import { isLive } from "@/lib/data/api";
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ComponentType, type ReactNode } from "react";
import { UNSAFE_PortalProvider } from "react-aria";

import { Dropdown, DropdownDivider, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { cx } from "@/components/agent-ui/utils/cx";
import { tabIndexFor, tabKeys } from "./a11y";
import dynamic from "next/dynamic";
import Link from "next/link";
import { useRouter } from "next/navigation";

// Loaded on demand so the kit never imports the frame's modules at load time.
const FrameSettings = dynamic(() => import("@/components/agent-frame/settings").then((m) => m.SettingsModal), { ssr: false });
// The one Flows library for the whole workspace (the store button beside search), on every agent page: BoardUI's
// Marketplace modal. Its address is ?open=flows (or flows:all, flows:scheduled, flows:connections, flows:flow:<id>).
const FlowsModal = dynamic(() => import("@/components/agent-frame/flows-modal").then((m) => m.FlowsModal), { ssr: false });
// The Mac app's "Run agents 24/7" button at the bottom of the sidebar; nothing on a server.
const SidebarAlwaysOn = dynamic(() => import("@/components/agent-frame/always-on").then((m) => m.SidebarAlwaysOn), { ssr: false });
// Add an agent (from a skill or described), on every page: ?open=add-agent | add-agent:<step>.
// "Chat with your team" (BoardUI's "Chat with your agents" modal + people): ?open=team-chat.
const TeamChatModal = dynamic(() => import("@/components/agent-frame/team-chat-modal").then((m) => m.TeamChatModal), { ssr: false });
const AddAgentModal = dynamic(() => import("@/components/agent-frame/add-agent").then((m) => m.AddAgentModal), { ssr: false });

import { BareIcon, WorkspaceProvider } from "./agent";
import { AgentAvatar, type AgentDef } from "./chat";
import { BehindProvider } from "./status";
import { NotSending } from "@/components/agent-frame/not-sending";
import { CommandPalette, CommandPaletteItem, CommandPaletteSection } from "@/components/agent-ui/base/command-palette/command-palette";
import { useKeptScroll } from "./keep";
import { LibraryView } from "./patterns/library";
import { EmptyState } from "./parts";

/** Landing pages' panels, registered by the app (components/agent-frame/landing.tsx) so the kit names no agent code. */
type LandingPanels = { LandingPages: ComponentType; LandingNew: ComponentType; LandingPage: ComponentType<{ id: string; tab?: string }>; PagesTab: ComponentType };
let landing: LandingPanels | null = null;
export function registerLanding(p: LandingPanels) { landing = p; }
export const landingPanels = () => landing;
import { HelpChat, type HelpLink } from "./patterns/help";
import { agentViews, pinId, pinView, unpinView, useAgentView, useIsPinned, useOpenView, usePins } from "./patterns/pins";
import { SchedulesView } from "./patterns/library";
import { peekView, runAction, useView } from "@/lib/data/hooks";
import { ScheduleEditor, scheduleKey } from "./patterns/schedule";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { scheduleById as regScheduleById, type ScheduleEntry } from "./patterns/registry";

/** A schedule by the server's id, or by the key a row made from its name (`s-morning-briefing`). */
export const findSchedule = (rows: ScheduleEntry[], key: string) => rows.find((s) => s.id === key) ?? rows.find((s) => scheduleKey(s.name) === key);

/** One schedule in the right panel, with the controls that save on the server (the same actions Work's rows use). */
function SchedulePanel({ id }: { id: string }) {
  const v = useView("frame.schedules");
  const s = findSchedule(v.data?.rows ?? [], id);
  if (!s) return <div className="px-1 pt-2"><EmptyState icon={RiCalendarScheduleLine} title={v.data ? t("Schedule not found") : t("Loading…")} hint={v.data ? t("It may have been deleted.") : undefined} /></div>;
  const fail = (what: string) => (e: Error) => { toast(what, { description: e.message, status: "error" }); throw e; };
  const live = !s.readOnly;
  return (
    <div className="px-1">
      <ScheduleEditor id={s.id} name={s.name} price={s.price} value={s.value} agent={s.agent} readOnly={s.readOnly} open inPanel nextAt={s.nextAt} tz={s.tz} payFrom={s.payFrom}
        onChange={live ? (value) => runAction("frame.updateSchedule", { id: s.id, value }).then(() => undefined).catch(fail(t("Didn't save"))) : undefined}
        onRunNow={live ? () => runAction("frame.runSchedule", { id: s.id }).then(() => undefined).catch(fail(t("Didn't start"))) : undefined}
        onSkip={live ? (undo) => runAction("frame.skipSchedule", { id: s.id, undo }).catch(fail(t("Couldn't skip"))) : undefined}
        onPayFrom={(budgetId) => { void runAction("frame.scheduleBudget", { id: s.id, budgetId }).catch(() => {}); }} />
      {s.note && <p className="px-1 pt-2 text-body-2-regular text-text-tertiary">{s.note}</p>}
    </div>
  );
}
import { msg, t, tn, tx } from "@/lib/i18n";

type IconComponent = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;

/** A team chat in the sidebar's Chats section (people and agents in one thread, like a channel). */
export type SidebarChat = { id: string; name: string; href: string; line?: string; unread?: boolean; mentions?: number; faces: AgentDef[]; people?: string[] };
/** What the workspace adds to every agent page's frame (the agent layout provides it): team chats and agents added
 *  from skills. Pages don't pass these; the frame reads them here. */
export type FrameExtras = { chats: SidebarChat[]; agents: AgentDef[]; activeChat?: string;
  /** Under the agents and team chats, in the same scrolling list: the person's playbooks. */
  below?: ReactNode;
  /** The workspace's own artifacts (a competitor's page, Work, Company…) for ids a page's resolver doesn't know, so
   *  anything opened from the Library or the Help chat works on every agent page. */
  resolve?: (id: string) => FrameArtifact | null;
  /** A last say over every panel before it shows (a real company's panels that would only show demo content get an
   *  empty state with the step that fills them). */
  gate?: (agent: string, art: FrameArtifact) => FrameArtifact };
export const FrameExtrasContext = createContext<FrameExtras>({ chats: [], agents: [] });
/** Resolves any panel id to its content, so the Library can show an item inside itself with "‹ Library". */
export const FrameResolveContext = createContext<(id: string) => FrameArtifact | null>(() => null);

/**
 * The chat-first frame:
 * - ONE frame always: agents left, chat middle, artifacts right. Work and Flows are artifacts too; they open in the
 *   right panel beside the chat (same header, the chat stays), and expand to full width. Nothing swaps the page.
 * - The right panel shows one focused thing per artifact (at most ~3 sections); the rest sits behind "Open full view".
 * Phones: the agent list is the home screen, a chat is full screen, an artifact is a sheet from the bottom.
 */

export type FrameArtifact = { id: string; label: string; icon: IconComponent; content: ReactNode; /** Wide by default (tables, the editor). */ wide?: boolean; /** At full width, use all of it (the editor, the brief, the plan board); others are centred at ~1040px. */ bleed?: boolean };
export type FrameState = { open: string[]; active?: string; expanded: boolean; profile: boolean };

type FrameApi = {
  openArtifact: (id: string, opts?: { expand?: boolean }) => void;
  closeArtifact: (id: string) => void;
  setExpanded: (on: boolean) => void;
  openProfile: () => void;
  /** Opens the Settings modal on a tab ("wallet", "team", "ai", or "tab:variant"), when the page hosts one. */
  openSettings: (tab: string) => void;
  state: FrameState;
};
const FrameContext = createContext<FrameApi>({ openArtifact: () => {}, closeArtifact: () => {}, setExpanded: () => {}, openProfile: () => {}, openSettings: () => {}, state: { open: [], expanded: false, profile: false } });
/** Inside the frame: open an artifact in the right panel (a sheet on phones), close it, expand it. */
export const useFrame = () => useContext(FrameContext);

type MenuItem = { label: string; href?: string; onSelect?: () => void; on?: boolean; /** Opens the frame's Settings modal on this tab (never the old /settings pages). */ settings?: string };
export type FrameLink = { icon: IconComponent; label: string; /** A stable id ("work") when the label changes with a count or the language. */ id?: string; href?: string; /** This link's page is the one open (Playbooks). */ on?: boolean; /** Opens something in place (the settings modal). */ onClick?: () => void; /** Opens the frame's Settings modal on this tab. */ settings?: string; /** A small menu instead of a link (Support, Appearance). */ menu?: MenuItem[] };
export type FrameTeam = { name: string; email?: string; initials: string; href: string; /** The company's logo, when it has one (replaces the initials). */ logo?: ReactNode; /** Switch company/workspace, Settings, Sign out (flows.md §0). */ menu?: MenuItem[] };

/** What a Find hit is, in a word. */
const HIT_KIND: Record<string, string> = { chat: msg("Chat"), draft: msg("Draft"), work: msg("Work"), note: msg("Note"), account: msg("Account"), competitor: msg("Competitor") };

/** The left column: search · Flows · new chat, the agents (each with needs-you / running), Support, Settings, the team. */
function AgentList({
  agents,
  active,
  onFlows,
  flowsOn,
  onNew,
  links,
  team,
  onAddAgent,
  onGroupChat,
}: {
  agents: AgentDef[];
  onAddAgent?: () => void;
  onGroupChat?: () => void;
  active?: string;
  onFlows?: () => void;
  flowsOn?: boolean;
  onNew?: () => void;
  links: FrameLink[];
  team?: FrameTeam;
}) {
  const [find, setFind] = useState(false);
  // Find over the company's own work too: chats, drafts, Work, notes, accounts, competitors.
  const [findQ, setFindQ] = useState("");
  const [askQ, setAskQ] = useState("");
  useEffect(() => { const h = window.setTimeout(() => setAskQ(findQ.trim()), 200); return () => window.clearTimeout(h); }, [findQ]); // ui-timer: wait for a pause in typing
  const found = useView("frame.find", { q: askQ }).data?.rows ?? [];
  const hits = askQ.length >= 2 ? found : [];
  const hitKeys = new Set(hits.map((h) => `${h.kind}:${h.id}`));
  const { openSettings, openArtifact } = useFrame();
  // The + menu is the same on every agent: a page that doesn't handle these gets the workspace's own.
  const router = useRouter();
  const addAgentHere = onAddAgent ?? (() => openArtifact("add-agent"));
  const teamChat = () => openArtifact("team-chat");
  // the + makes a playbook; a team chat starts from the chat list or ⌘K.
  const newPlaybook = () => router.push("/agent/playbooks/new");
  void onGroupChat; // kept for callers; the + menu now starts team chats
  // Switching agents is client-side: the list keeps its scroll, the next agent is fetched on hover.
  const navRef = useRef<HTMLElement>(null);
  useKeptScroll("agent-list", navRef);
  // More agents below the fold: the list's bottom edge fades (human review; // and the last agent was cut in half on desktop with nothing saying the list scrolls).
  const [below, setBelow] = useState(false);
  const checkBelow = useCallback(() => { const n = navRef.current; setBelow(!!n && n.scrollHeight - n.scrollTop - n.clientHeight > 8); }, []);
  useEffect(() => { checkBelow(); const n = navRef.current; if (!n) return; const ro = new ResizeObserver(checkBelow); ro.observe(n); return () => ro.disconnect(); }, [checkBelow]);
  // The open agent is always in view (after the kept scroll is put back).
  useEffect(() => { const t = setTimeout(() => navRef.current?.querySelector('[aria-current="page"]')?.scrollIntoView({ block: "center" }), 0); return () => clearTimeout(t); }, [active]);
  const extras = useContext(FrameExtrasContext);
  const everyone = [...agents, ...extras.agents.filter((x) => !agents.some((a) => a.id === x.id))];
  const shown = everyone;
  const chats = extras.chats;
  const pill = "flex h-11 flex-1 cursor-pointer items-center justify-center gap-0.5 rounded-full p-2 lg:h-9 transition-colors outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring";
  return (
    <>
      <div className="flex items-center gap-2">
        {/* Find anything (BoardUI's Command Palette, ⌘K): agents, team chats and what you can start. */}
        <button type="button" aria-label={t("Find an agent or chat")} data-hint={t("Find (⌘K)")} onClick={() => setFind(true)} className={cx(pill, "bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover")}>
          <RiSearchLine className="size-5" aria-hidden />
        </button>
        <CommandPalette isOpen={find} onOpenChange={(o) => { setFind(o); if (!o) setFindQ(""); }} aria-label={t("Find")} placeholder={t("Find a chat, a draft, an agent or something to do")}
          inputValue={findQ} onInputChange={setFindQ}
          // A hit from your work matched somewhere in its text, not only its title: it always shows.
          filter={(text, q) => hitKeys.has(text.split("\u0001")[1] ?? "") || text.toLocaleLowerCase().includes(q.toLocaleLowerCase())}
          emptyState={askQ.length >= 2 && askQ !== findQ.trim() ? t("Looking…") : t("Nothing called that in your chats, drafts or work.")}
          onAction={(k) => { const key = String(k);
            if (key.startsWith("hit:")) { const h = hits.find((x) => `hit:${x.kind}:${x.id}` === key); if (h?.kind === "chat") void import("@/components/agent-frame/past-chats").then((m) => { m.openChat(h.agent, h.id); router.push(h.href); }); else if (h) router.push(h.href); return; }
            if (key.startsWith("go:")) router.push(key.slice(3)); else if (key === "new") onNew?.(); else if (key === "team") teamChat(); else if (key === "playbook") newPlaybook(); else if (key === "add") addAgentHere(); else if (key === "flows") onFlows?.(); }}>
          {hits.length > 0 && (
            <CommandPaletteSection title={t("Your work")}>
              {hits.map((h) => (
                <CommandPaletteItem key={`${h.kind}:${h.id}`} id={`hit:${h.kind}:${h.id}`} textValue={`${h.title}\u0001${h.kind}:${h.id}`} description={tx(HIT_KIND[h.kind] ?? "")}
                  leading={<AgentAvatar tint={(everyone.find((a) => a.id === h.agent) ?? everyone[0])!.tint} agent={h.agent} size="xs" badge={false} />}>
                  {/* Title first, the words around the match under it (re-test: a long line pushed the title out). */}
                  <span className="flex min-w-0 flex-col"><span className="truncate">{h.title}</span>{h.line && <span className="truncate text-body-2-regular text-text-tertiary">{h.line}</span>}</span>
                </CommandPaletteItem>
              ))}
            </CommandPaletteSection>
          )}
          <CommandPaletteSection title={t("Agents")}>
            {everyone.map((a) => <CommandPaletteItem key={a.id} id={`go:${a.href}`} textValue={a.name} description={a.line} leading={<AgentAvatar tint={a.tint} agent={a.id} look={a.look} size="xs" badge={false} />}>{a.name}</CommandPaletteItem>)}
          </CommandPaletteSection>
          {extras.chats.length > 0 && (
            <CommandPaletteSection title={t("Team chats")}>
              {extras.chats.map((c) => <CommandPaletteItem key={c.id} id={`go:${c.href}`} textValue={c.name} icon={RiGroupLine}>{c.name}</CommandPaletteItem>)}
            </CommandPaletteSection>
          )}
          <CommandPaletteSection title={t("Start")}>
            {onNew && <CommandPaletteItem id="new" icon={RiChat3Line} textValue={t("New chat")}>{t("New chat")}</CommandPaletteItem>}
            <CommandPaletteItem id="playbook" icon={RiBookOpenLine} textValue={t("New playbook")}>{t("New playbook")}</CommandPaletteItem>
            <CommandPaletteItem id="team" icon={RiGroupLine} textValue={t("New team chat")}>{t("New team chat")}</CommandPaletteItem>
            <CommandPaletteItem id="add" icon={RiUserAddLine} textValue={t("Add an agent")}>{t("Add an agent")}</CommandPaletteItem>
            {onFlows && <CommandPaletteItem id="flows" icon={RiStore2Line} textValue={t("Open Plays")}>{t("Open Plays")}</CommandPaletteItem>}
          </CommandPaletteSection>
        </CommandPalette>
        <button
          type="button"
          aria-label={t("Plays")}
          data-hint={t("Plays, playbooks, tools and connections")}
          onClick={onFlows}
          className={cx(pill, "flex-[1.7] gap-1.5", flowsOn ? "bg-background-tertiary-hover text-text-primary" : "bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover")}
        >
          <RiStore2Line className="size-5" aria-hidden />
          <span className="text-[14px] leading-5 font-medium text-text-secondary">{t("Plays")}</span>
        </button>
        {/* The blue + (BoardUI): a small menu when there is more than a new chat to start. */}
        {onNew ? (
          <Dropdown>
            <DropdownTrigger aria-label={t("New")} className={cx(pill, "bg-linear-to-b from-accent-500 to-accent-600 text-white shadow-nav-selected")}>
              <RiAddLine className="size-5" aria-hidden />
            </DropdownTrigger>
            <DropdownPopover aria-label={t("New")} placement="bottom start" className="w-[300px]">
              <NewItem icon={RiChat3Line} title={t("New chat")} line={t("Start fresh with this agent.")} onSelect={onNew} />
              <NewItem icon={RiBookOpenLine} title={t("New playbook")} line={t("Describe it and we'll build it.")} onSelect={newPlaybook} />
              <NewItem icon={RiUserAddLine} title={t("Add an agent")} line={t("From a skill, or describe it.")} onSelect={addAgentHere} />
            </DropdownPopover>
          </Dropdown>
        ) : (
          <button type="button" aria-label={t("New chat")} data-hint={t("New chat")} onClick={onNew} className={cx(pill, "bg-linear-to-b from-accent-500 to-accent-600 text-white shadow-nav-selected")}>
            <RiAddLine className="size-5" aria-hidden />
          </button>
        )}
      </div>
      <nav ref={navRef} onScroll={checkBelow} aria-label={t("Agents")} className={cx("-mx-1 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto px-1 pb-6 [scrollbar-width:none] hover:[scrollbar-width:thin]", below && "[mask-image:linear-gradient(to_bottom,black_calc(100%-56px),transparent)]")}>
        {shown.map((a) => {
          const on = a.id === active;
          // The calm list: no dots on faces; needs you is said in the line. Nothing running is shown.
          const face = a.off ? "off" : a.needs || a.stopped ? "needs" : a.waiting ? "waiting" : "idle";
          return (
            <div key={a.id} className={cx("relative flex h-[46px] shrink-0 items-center gap-2.5 rounded-xl p-1 transition-colors", on ? "bg-background-tertiary-default" : "hover:bg-background-tertiary-default")}>
              <AgentAvatar tint={a.tint} agent={a.id} look={a.look} size="md" state={face} badge={false} />
              {/* BoardUI: row pitch 62 (54 + 8), name to line 22 (20 + 2). */}
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                {/* Client-side links: the frame stays put, only the chat and panel change; fetched on hover. */}
                <Link href={a.href} prefetch onMouseEnter={() => router.prefetch(a.href)} onFocus={() => router.prefetch(a.href)} aria-current={on ? "page" : undefined} className="truncate text-[14px] leading-5 font-medium text-text-primary after:absolute after:inset-0 after:rounded-xl">
                  {a.name}
                </Link>
                <AgentLine a={a} />
              </span>
            </div>
          );
        })}
        {/* Group chats sit in the same list, under the agents (BoardUI's multi-agent chat): stacked faces, name, last line. */}
        {chats.length > 0 && (
          <>
            {chats.map((c) => {
              const on = c.id === extras.activeChat;
              return (
                <div key={c.id} className={cx("relative flex h-[46px] shrink-0 items-center gap-2.5 rounded-xl p-1 transition-colors", on ? "bg-background-tertiary-default" : "hover:bg-background-tertiary-default")}>
                  <GroupFace faces={c.faces} people={c.people} />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <Link href={c.href} prefetch onMouseEnter={() => router.prefetch(c.href)} aria-current={on ? "page" : undefined} className={cx("truncate text-[14px] leading-5 text-text-primary after:absolute after:inset-0 after:rounded-xl", "font-medium")}>{c.name}</Link>
                    {c.line && <span className="truncate text-[14px] leading-5 text-text-tertiary">{c.line}</span>}
                  </span>
                  {c.mentions ? <span role="img" aria-label={tn(c.mentions, "{count} mention", "{count} mentions")} className="flex h-5 min-w-5 shrink-0 items-center justify-center rounded-full bg-accent-500 px-1.5 text-[12px] font-medium text-white tabular-nums">@{c.mentions > 1 ? c.mentions : ""}</span>
                    : c.unread ? <span role="img" aria-label={t("Unread")} className="me-1 size-2 shrink-0 rounded-full bg-accent-500" /> : null}
                </div>
              );
            })}
          </>
        )}
        {shown.length === 0 && <p className="px-2 py-3 text-body-2-regular text-text-tertiary">{t("No agent called that")}</p>}
        {extras.below}
      </nav>
      <div className="flex flex-col gap-1 lg:gap-0">
        {links.map(({ icon: Icon, label, href, menu, onClick, settings, on }) => onClick || settings ? (
          <button key={label} type="button" aria-current={on ? "page" : undefined} onClick={onClick ?? (() => openSettings(settings!))} className={cx("flex min-h-11 w-full cursor-pointer items-center gap-0.5 rounded-[10px] p-2 text-start text-[14px] leading-5 lg:text-[13px] font-medium outline-none hover:bg-background-tertiary-default focus-visible:ring-2 focus-visible:ring-border-focus-ring lg:h-7 lg:py-1 lg:min-h-0", on ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>
            <Icon className="size-5 shrink-0 lg:size-4 text-foreground-icon-secondary" aria-hidden />
            <span className="px-1">{typeof label === "string" ? tx(label) : label}</span>
          </button>
        ) : menu ? (
          <Dropdown key={label}>
            <DropdownTrigger className="flex min-h-11 w-full cursor-pointer items-center gap-0.5 rounded-[10px] p-2 text-start text-[14px] leading-5 lg:text-[13px] font-medium text-text-secondary outline-none hover:bg-background-tertiary-default focus-visible:ring-2 focus-visible:ring-border-focus-ring lg:h-7 lg:py-1 lg:min-h-0">
              <Icon className="size-5 shrink-0 lg:size-4 text-foreground-icon-secondary" aria-hidden />
              <span className="px-1">{typeof label === "string" ? tx(label) : label}</span>
            </DropdownTrigger>
            <DropdownPopover aria-label={typeof label === "string" ? tx(label) : label} placement="top start" className="w-60">
              {menu.map((m) => (
                <DropdownItem key={m.label} selected={m.on} onSelect={() => (m.onSelect ? m.onSelect() : m.settings ? openSettings(m.settings) : m.href && window.location.assign(m.href))}>{tx(m.label)}</DropdownItem>
              ))}
            </DropdownPopover>
          </Dropdown>
        ) : (
          <a key={label} href={href} className="flex min-h-11 items-center gap-0.5 rounded-[10px] p-2 text-[14px] leading-5 lg:text-[13px] font-medium text-text-secondary hover:bg-background-tertiary-default lg:h-7 lg:py-1 lg:min-h-0">
            <Icon className="size-5 shrink-0 lg:size-4 text-foreground-icon-secondary" aria-hidden />
            <span className="px-1">{typeof label === "string" ? tx(label) : label}</span>
          </a>
        ))}
      </div>
      <SidebarAlwaysOn />
      {team && (team.menu ? (
        <Dropdown>
          <DropdownTrigger className="flex h-14 w-full cursor-pointer items-center gap-2 rounded-xl bg-background-tertiary-default py-1.5 ps-2 pe-3.5 text-start outline-none hover:bg-background-tertiary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring">
            <TeamFace team={team} />
            <RiArrowDownSLine className="ms-auto size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
          </DropdownTrigger>
          <DropdownPopover aria-label={t("Company")} placement="top start" className="w-60">
            {team.menu.map((m) => (
              <DropdownItem key={m.label} selected={m.on} onSelect={() => (m.onSelect ? m.onSelect() : m.settings ? openSettings(m.settings) : m.href && window.location.assign(m.href))}>{tx(m.label)}</DropdownItem>
            ))}
          </DropdownPopover>
        </Dropdown>
      ) : (
        // The account card opens the frame's Settings (nothing in /agent leaves /agent).
        <button type="button" onClick={() => openSettings("account")} className="flex h-14 w-full cursor-pointer items-center gap-2 rounded-xl bg-background-tertiary-default py-1.5 ps-2 pe-3.5 text-start hover:bg-background-tertiary-hover">
          <TeamFace team={team} />
        </button>
      ))}
    </>
  );
}

/** A team chat's face: up to three faces (agents, then people's initials) overlapped in a 40 px square. */
export function GroupFace({ faces, people = [], size = 40 }: { faces: AgentDef[]; people?: string[]; size?: number }) {
  const items: ReactNode[] = [
    ...people.slice(0, 2).map((p) => <span key={p} className="flex size-full items-center justify-center rounded-full bg-background-tertiary-hover text-[11px] font-semibold text-text-secondary ring-2 ring-background-secondary-default">{p.slice(0, 1)}</span>),
    ...faces.slice(0, 3).map((f) => <AgentAvatar key={f.id} tint={f.tint} agent={f.id} look={f.look} size="xs" badge={false} />),
  ].slice(0, 3);
  const at = [[0, 0], [size * 0.45, size * 0.05], [size * 0.2, size * 0.45]];
  return (
    <span aria-hidden className="relative shrink-0" style={{ width: size, height: size }}>
      {items.map((n, i) => <span key={i} className="absolute flex items-center justify-center" style={{ left: at[i]![0], top: at[i]![1], width: size * 0.55, height: size * 0.55 }}>{n}</span>)}
    </span>
  );
}

/** A row in the blue + menu: an icon tile, the action, one grey line (BoardUI's Create menu). */
function NewItem({ icon: Icon, title, line, onSelect }: { icon: IconComponent; title: string; line: string; onSelect: () => void }) {
  return (
    <DropdownItem onSelect={onSelect} className="h-auto items-center gap-3 py-2">
      <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-background-tertiary-default text-foreground-icon-secondary"><Icon className="size-[18px]" aria-hidden /></span>
      <span className="flex min-w-0 flex-col text-start">
        <span className="text-[14px] leading-5 font-medium text-text-primary">{title}</span>
        <span className="text-[13px] leading-[18px] whitespace-nowrap text-text-tertiary">{line}</span>
      </span>
    </DropdownItem>
  );
}

function TeamFace({ team }: { team: FrameTeam }) {
  return (
    <>
      {/* The app's logo on a square tile (BoardUI's account card). */}
      {team.logo ?? <span className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-linear-to-b from-accent-500 to-accent-600 text-[14px] font-semibold text-white">{team.initials}</span>}
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-[14px] leading-5 font-medium text-text-primary">{team.name}</span>
        {team.email && <span className="truncate text-[14px] leading-5 text-text-secondary">{team.email}</span>}
      </span>
    </>
  );
}

/** An agent row's second line, by priority (flows.md §0): Stopped (amber) › N need you (blue) › N running › Waiting ›
 *  last thing it did › nothing. The state is always said in words beside the face. */
function AgentLine({ a }: { a: AgentDef }) {
  // One plain grey line (calm pass): "Needs you: reconnect LinkedIn", or what it's waiting on, or its last line. No
  // counts, spinners or coloured text in the list.
  const line = a.off ?? a.line ?? (a.stopped ? t("Needs you: {what}", { what: `${a.stopped.charAt(0).toLowerCase()}${a.stopped.slice(1)}` }) : a.waiting ?? a.last ?? a.preview);
  return line ? <span className="truncate text-[14px] leading-5 text-text-tertiary">{line}</span> : null;
}

export const DEFAULT_LINKS: FrameLink[] = [ // data-ok: sidebar links
  { icon: RiSettings4Line, label: msg("Settings"), settings: "account" },
];

/**
 * The frame. `state` + `onState` keep what's open in the address (so Back on a phone closes the sheet and a link can
 * open an artifact). `resolve` turns an artifact id ("work", "page:abc") into what the panel shows.
 */
export function AgentFrame({
  agents,
  agent,
  home = false,
  state,
  onState,
  resolve,
  profile,
  header,
  center,
  onNew,
  links = DEFAULT_LINKS,
  team,
  banner,
  onAddAgent,
  onGroupChat,
  overlay,
  onSettings,
  page,
}: {
  /** A page of its own in the main area instead of the chat (Playbooks, the Gumloop layout): the sidebar stays, no
   *  agent is picked, no chat header or composer. */
  page?: ReactNode;
  /** What useFrame().openSettings(tab) does on this page (open the Settings modal on that tab). */
  onSettings?: (tab: string) => void;
  /** "Add an agent" in the blue + menu (F21). */
  onAddAgent?: () => void;
  /** "New group chat" in the blue + menu. */
  onGroupChat?: () => void;
  /** Something drawn over the frame (the settings modal, a full-frame notice). */
  overlay?: ReactNode;
  agents: AgentDef[];
  agent?: AgentDef;
  /** Phones show the agent list instead of the chat. */
  home?: boolean;
  state: FrameState;
  onState: (next: FrameState, how?: "push" | "replace") => void;
  resolve: (id: string) => FrameArtifact | null;
  profile?: ReactNode;
  /** The chat header (agent chip, Work, …). */
  header?: ReactNode;
  /** The chat: thread and composer. */
  center: ReactNode;
  onNew?: () => void;
  links?: FrameLink[];
  team?: FrameTeam;
  banner?: ReactNode;
}) {
  const [portal, setPortal] = useState<HTMLDivElement | null>(null);
  // Pages that don't host their own Settings modal get the frame's (the same modal the Chief of staff opens).
  const [settingsTab, setSettingsTab] = useState<string | null>(null);
  const { resolve: extrasResolve, gate } = useContext(FrameExtrasContext);
  const openView = useOpenView(agent?.id);
  // "flows…" is always the workspace's Flows library (a modal, never a panel), whatever the page's own resolver says.
  const flowsId = state.open.find((id) => id === "flows" || id.startsWith("flows:"));
  const addId = state.open.find((id) => id === "add-agent" || id.startsWith("add-agent:"));
  const teamId = state.open.find((id) => id === "team-chat");
  // The Library (pattern 1) is the frame's own artifact on every page: ?open=library | library:<kind or item id>.
  const resolveAll = (id: string): FrameArtifact | null => { const art = resolveRaw(id); return art && gate ? gate(agent?.id ?? "chief", art) : art; };
  const resolveRaw = (id: string): FrameArtifact | null => {
    if (id === "library" || id.startsWith("library:")) return { id, label: t("Library"), icon: RiBookShelfLine, content: <LibraryView initial={id.split(":").slice(1).join(":") || undefined} />, wide: true, bleed: true };
    // Landing pages, from any agent: the list, a new page (the real B2B pages), one page with its tabs.
    if (id === "landing" || id.startsWith("landing:")) {
      const [, sub, tab] = id.split(":");
      const L = landingPanels();
      if (!L) return null;
      return sub === "new" ? { id, label: t("New landing page"), icon: RiLayoutLine, content: <L.LandingNew />, wide: true, bleed: true }
        : sub ? { id, label: t("Landing page"), icon: RiLayoutLine, content: <L.LandingPage id={sub} tab={tab} />, wide: true, bleed: true }
        : { id, label: t("Landing pages"), icon: RiLayoutLine, content: <L.LandingPages />, wide: true };
    }
    // Any listed schedule opens here, the same editor everywhere (pattern 5).
    if (id === "schedules" || id.startsWith("schedules:")) return { id, label: t("Schedules"), icon: RiCalendarScheduleLine, content: <SchedulesView agent={id.slice(10) || undefined} /> };
    // A schedule opens with its controls: change when
    // and how often, pause, Skip next, Run now. Work's rows opened "Panel not found" (they were keyed by
    // name, the panel looked them up by the server's id) and the panel's editor had no handlers, so it was read-only.
    if (id.startsWith("schedule:")) { const key = id.slice(9); const s = findSchedule(peekView("frame.schedules")?.rows ?? [], key) ?? regScheduleById(key); return { id, label: s?.name ?? t("Schedule"), icon: RiCalendarScheduleLine, content: <SchedulePanel id={key} /> }; }
    return resolve(id) ?? extrasResolve?.(id) ?? null;
  };
  // Audit minor 12: a link to a panel that doesn't exist opens one that says so, with a way back (never nothing).
  const notFound = (id: string): FrameArtifact => ({ id, label: t("Not found"), icon: RiFileTextLine, content: (
    <div className="px-1 pt-2"><EmptyState icon={RiFileTextLine} title={t("Panel not found")} hint={t("This link doesn't open anything.")}
      action={<button type="button" onClick={() => apiRef.current.closeArtifact(id)} className="flex h-9 cursor-pointer items-center rounded-full bg-background-primary-default px-4 text-body-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover max-lg:h-11">{t("Close the panel")}</button>} /></div>
  ) });
  const items = state.open.filter((id) => id !== flowsId && id !== addId && id !== teamId).map((id) => resolveAll(id) ?? notFound(id));
  const viewPage: ReactNode = openView ? ("render" in openView && openView.render
    ? (gate ? gate(agent?.id ?? "chief", { id: openView.open, label: openView.label, icon: openView.icon ?? RiBookShelfLine, content: openView.render() }).content : openView.render())
    : resolveAll(openView.open)?.content ?? null) : null;
  const current = items.find((a) => a.id === state.active) ?? items.at(-1);
  const panelOpen = state.profile || items.length > 0;
  const expanded = state.expanded && panelOpen;
  // The chat never gets narrower than 380 px. When the sidebar + panel leave less, the panel covers the chat
  // and the "Chat" rail brings it back (same as Full width, but the agents list stays).
  const [winW, setWinW] = useState(() => (typeof window === "undefined" ? 1440 : window.innerWidth));
  useEffect(() => { const f = () => setWinW(window.innerWidth); window.addEventListener("resize", f); return () => window.removeEventListener("resize", f); }, []);
  const panelW = state.profile ? 340 : current?.wide ? 560 : 460;
  const tight = panelOpen && !expanded && winW >= 1024 && winW - 24 - 260 - 32 - panelW < 380;
  const covered = expanded || tight;

  const api: FrameApi = {
    state,
    openArtifact: (id, opts) =>
      onState({ open: state.open.includes(id) ? state.open : [...state.open, id].slice(-4), active: id, expanded: opts?.expand ?? state.expanded, profile: false }, state.open.length ? "replace" : "push"),
    closeArtifact: (id) => {
      const open = state.open.filter((x) => x !== id);
      onState({ open, active: open.at(-1), expanded: open.length ? state.expanded : false, profile: false }, "replace");
    },
    setExpanded: (on) => onState({ ...state, expanded: on }, "replace"),
    openProfile: () => onState({ ...state, profile: true }, state.open.length ? "replace" : "push"),
    openSettings: (tab) => { window.dispatchEvent(new CustomEvent("agent-frame:settings-page", { detail: tab })); if (onSettings) onSettings(tab); else setSettingsTab(tab); },
  };
  // The Help chat and Settings can be opened from anywhere too: "agent-frame:help", "agent-frame:settings".
  const [help, setHelp] = useState(false);
  useEffect(() => {
    const h = () => setHelp((x) => !x);
    const st = (e: Event) => { const t = (e as CustomEvent<string>).detail; if (t) apiRef.current.openSettings(t); };
    window.addEventListener("agent-frame:help", h); window.addEventListener("agent-frame:settings", st);
    return () => { window.removeEventListener("agent-frame:help", h); window.removeEventListener("agent-frame:settings", st); };
  }, []);
  const supportLinks: HelpLink[] = (links.find((l) => l.label === "Help")?.menu ?? []).map((m) => ({ label: tx(m.label), href: m.href, onSelect: m.onSelect ?? (m.settings ? () => api.openSettings(m.settings!) : undefined) }));
  // Anything can ask the frame to open something (a typed ask, a tool, the Library): window "agent-frame:go".
  const apiRef = useRef(api); apiRef.current = api;
  useEffect(() => {
    const f = (e: Event) => { const id = (e as CustomEvent<string>).detail; if (id) apiRef.current.openArtifact(id); };
    window.addEventListener("agent-frame:go", f); return () => window.removeEventListener("agent-frame:go", f);
  }, []);
  // ⌘N (Ctrl+N off a Mac) starts a new chat with this agent, ⌘, opens Settings. The Mac app's menu sends the
  // same two as window "gtm:menu" with detail "new-chat" | "settings".
  const onNewRef = useRef(onNew); onNewRef.current = onNew;
  useEffect(() => {
    const run = (what: string) => {
      if (what === "new-chat") { onNewRef.current?.(); return true; }
      if (what === "settings") { apiRef.current.openSettings("account"); return true; }
      return false;
    };
    const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey || e.shiftKey || !(mac ? e.metaKey : e.ctrlKey)) return;
      const what = e.key.toLowerCase() === "n" ? (onNewRef.current ? "new-chat" : "") : e.key === "," ? "settings" : "";
      if (what && run(what)) e.preventDefault();
    };
    const onMenu = (e: Event) => { const d = (e as CustomEvent<string>).detail; if (d) run(d); };
    window.addEventListener("keydown", onKey); window.addEventListener("gtm:menu", onMenu);
    return () => { window.removeEventListener("keydown", onKey); window.removeEventListener("gtm:menu", onMenu); };
  }, []);
  const closePanel = () => onState({ open: [], active: undefined, expanded: false, profile: false }, "replace");
  // Esc (keyboard round): leaves full width first, then closes the panel. Not while typing, in a menu or a
  // dialog (those close themselves), and never when something else already handled it.
  useEffect(() => {
    if (!panelOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      const t = e.target as HTMLElement | null;
      if (t?.closest("input, textarea, select, [contenteditable='true'], [role='dialog'], [role='menu'], [role='listbox']")) return;
      if (document.querySelector("[role='dialog'], [role='menu']")) return;
      if (state.expanded) onState({ ...state, expanded: false }, "replace"); else closePanel();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }); // eslint-disable-line react-hooks/exhaustive-deps

  const panelHeader = state.profile ? (
    <div className="flex h-12 shrink-0 items-center gap-2">
      <h2 className="min-w-0 flex-1 truncate ps-5 text-center text-[14px] leading-5 font-medium tracking-normal text-text-primary">{agent?.name}</h2>
      <button type="button" aria-label={t("Close")} onClick={() => onState({ ...state, profile: false }, "replace")} className="flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-tertiary hover:bg-background-tertiary-hover max-lg:size-8"><RiCloseLine className="size-[11px]" aria-hidden /></button>
    </div>
  ) : (
    <div className="flex h-12 shrink-0 items-center gap-1">
      {/* One title, like the reference: tabs appear only when two or more things are open. */}
      {/* BoardUI: one centred title when one thing is open; tabs only when two or more are. */}
      {items.length < 2 ? <span className="min-w-0 flex-1 truncate ps-20 text-center text-headline-medium text-text-primary max-lg:ps-10">{current?.label}</span> : <TabStrip activeId={current?.id}>
        {items.map((a) => {
          const on = a.id === current?.id;
          const Icon = a.icon;
          return (
            <span key={a.id} className={cx("group flex h-9 shrink-0 items-center rounded-full ps-3 transition-colors max-lg:h-11", items.length > 1 ? "pe-1" : "pe-3", on ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>
              <button type="button" role="tab" aria-selected={on} tabIndex={tabIndexFor(on, items[0] === a, !!current)} onClick={() => onState({ ...state, active: a.id }, "replace")} className="flex cursor-pointer items-center gap-1.5 whitespace-nowrap text-body-medium outline-none focus-visible:underline">
                <Icon className="size-4 shrink-0" aria-hidden />
                {a.label}
              </button>
              {items.length > 1 && (
                <button type="button" aria-label={t("Close {name}", { name: a.label })} data-hint={t("Close {name}", { name: a.label })} onClick={() => api.closeArtifact(a.id)}
                  className={cx("ms-1 flex size-6 cursor-pointer items-center justify-center rounded-full hover:bg-background-tertiary-default max-lg:size-8", on ? "opacity-100" : "opacity-0 group-hover:opacity-100 focus-visible:opacity-100 max-lg:hidden")}>
                  <RiCloseLine className="size-3.5" aria-hidden />
                </button>
              )}
            </span>
          );
        })}
      </TabStrip>}
      {agent && current && agentViews(agent.id).length > 0 && <PinButton agent={agent.id} open={current.id} label={current.label} />}
      <BareIcon icon={expanded ? RiCollapseDiagonalLine : RiExpandDiagonalLine} aria-label={expanded ? t("Narrow view") : t("Full width")} onClick={() => api.setExpanded(!expanded)} className={expanded ? undefined : "max-lg:hidden"} />
      <BareIcon icon={RiCloseLine} aria-label={t("Close the panel")} onClick={closePanel} />
    </div>
  );

  return (
    <FrameContext.Provider value={api}>
     <FrameResolveContext.Provider value={resolveAll}>
      <WorkspaceProvider value={{ openTab: (id?: string) => id && api.openArtifact(id), tab: current?.id ?? "" }}>
        <UNSAFE_PortalProvider getContainer={() => portal ?? document.body}>
          <BehindProvider>
            <div className="gtm-agent flex h-dvh w-full flex-col bg-background-full">
            <NotSending />
            <div className="gtm-agent relative flex min-h-0 w-full flex-1 overflow-clip bg-background-full lg:gap-4 lg:p-3">
              {banner && <div className="fixed inset-x-2 top-[max(0.5rem,env(safe-area-inset-top))] z-[60] lg:hidden">{banner}</div>}
              <aside
                className={cx(
                  "h-full w-full shrink-0 flex-col gap-3 p-3 pt-[max(0.75rem,env(safe-area-inset-top))] lg:w-[260px] lg:p-[7px] lg:rounded-3xl lg:border lg:border-border-button-white lg:bg-background-secondary-default lg:shadow-sidebar",
                  home ? "flex" : "hidden lg:flex",
                  // Full width means full width: the agents list steps aside too (the chat stays one click away).
                  expanded && "lg:hidden",
                )}
              >
                <AgentList
                  agents={agents}
                  active={page ? undefined : agent?.id}
                  onFlows={() => api.openArtifact("flows")}
                  flowsOn={!!flowsId}
                  onNew={onNew}
                  links={withLibrary(links, () => api.openArtifact("library"), () => (isLive("frame.session") ? api.openSettings("connections") : api.openArtifact("flows:connections")))}
                  team={team}
                  onAddAgent={onAddAgent}
                  onGroupChat={onGroupChat}
                />
              </aside>

              <main
                className={cx(
                  // clip, not hidden: a hidden box still scrolls when something out of view gets the focus, with no way back.
                  "relative min-h-0 min-w-0 flex-1 flex-col overflow-clip bg-background-secondary-default lg:rounded-3xl",
                  home ? "hidden lg:flex" : "flex",
                  covered && "lg:hidden",
                )}
              >
                {/* One heading per screen for screen readers: the open agent. */}
                <h1 className="sr-only">{agent?.name ?? "GTM Engineers"}</h1>
                {page ? <div data-frame-page className="flex min-h-0 flex-1 flex-col">{page}</div> : <>
                {header}
                {viewPage && <div data-view-page className="min-h-0 flex-1 overflow-y-auto px-4 pt-2 pb-4"><div className="@container mx-auto w-full max-w-[880px] has-[[data-work-board]]:max-w-none">{viewPage}</div></div>}
                <div data-view-open={viewPage ? "" : undefined} className={cx("flex flex-col", viewPage ? "shrink-0" : "min-h-0 flex-1")}>{center}</div>
                </>}
              </main>

              {covered && (
                <button
                  type="button"
                  onClick={() => (expanded ? api.setExpanded(false) : closePanel())}
                  className="hidden h-full w-16 shrink-0 cursor-pointer flex-col items-center gap-2 rounded-3xl bg-background-secondary-default py-3 text-foreground-icon-secondary hover:bg-background-secondary-hover lg:flex"
                >
                  <RiChat3Line className="mt-1.5 size-5" aria-hidden />
                  <span className="text-caption-1-medium text-text-tertiary">{t("Chat")}</span>
                </button>
              )}

              {panelOpen && (
                <>
                  <div className="fixed inset-0 z-40 bg-black/40 lg:hidden" aria-hidden onClick={closePanel} />
                  <section
                    aria-label={state.profile ? t("Agent profile") : current?.label ?? t("Open work")}
                    className={cx(
                      "z-50 flex min-h-0 min-w-0 flex-col bg-background-full",
                      "max-lg:fixed max-lg:inset-x-0 max-lg:top-[max(2rem,env(safe-area-inset-top))] max-lg:bottom-0 max-lg:rounded-t-3xl max-lg:px-4 max-lg:pb-[env(safe-area-inset-bottom)] max-lg:shadow-dropdown",
                      covered ? "lg:flex-1" : state.profile ? "lg:w-[340px] lg:shrink-0" : current?.wide ? "lg:w-[560px] lg:shrink-0" : "lg:w-[460px] lg:shrink-0",
                    )}
                  >
                    <span className="mx-auto mt-2 h-1 w-10 shrink-0 rounded-full bg-background-tertiary-hover lg:hidden" aria-hidden />
                    {panelHeader}
                    <div className="relative min-h-0 flex-1 overflow-x-hidden overflow-y-auto">
                      <div className={cx("@container flex min-w-0 flex-col gap-4 px-1 pt-2 pb-6 lg:ps-1 lg:pe-3 lg:pt-1", expanded && !state.profile && !current?.bleed && "lg:mx-auto lg:w-full lg:max-w-[1040px]", expanded && current?.bleed && "h-full")}>{state.profile ? profile : current?.content}</div>
                    </div>
                  </section>
                </>
              )}
              {/* Only once the pop-over spot below exists: a dialog drawn before it went to the page body, hid the
                  whole page (#root, itself included) as "outside the dialog", then moved here with the page still unclickable.
                  A Settings link in a chat answer did exactly that. The same for every dialog below. */}
              {portal && overlay}
              {portal && !onSettings && settingsTab && <FrameSettings open initial={settingsTab} onClose={() => setSettingsTab(null)} />}
              <HelpChat open={!!portal && help} onClose={() => setHelp(false)} links={[...supportLinks, ...(supportLinks.some((l) => /docs/i.test(l.label)) ? [] : [{ label: t("Docs"), href: "https://docs.example.com" }])]} />
              {portal && teamId && <TeamChatModal onClose={() => onState({ ...state, open: state.open.filter((x) => x !== teamId), active: state.active === teamId ? undefined : state.active }, "replace")} />}
              {portal && addId && (
                <AddAgentModal id={addId}
                  onNav={(next) => onState({ ...state, open: [...state.open.filter((x) => x !== addId), next], active: state.active === addId ? undefined : state.active }, "replace")}
                  onClose={() => onState({ ...state, open: state.open.filter((x) => x !== addId), active: state.active === addId ? undefined : state.active }, "replace")} />
              )}
              {portal && flowsId && (
                <FlowsModal id={flowsId} current={agent?.id}
                  onNav={(next) => onState({ ...state, open: [...state.open.filter((x) => x !== flowsId), next], active: state.active === flowsId ? undefined : state.active }, "replace")}
                  onClose={() => onState({ ...state, open: state.open.filter((x) => x !== flowsId), active: state.active === flowsId ? undefined : state.active }, "replace")} />
              )}
              {/* Pop-overs, menus and dialogs render here, inside the agent root, so they get its theme. */}
              <div ref={setPortal} className="contents" />
            </div>
            </div>
          </BehindProvider>
        </UNSAFE_PortalProvider>
      </WorkspaceProvider>
     </FrameResolveContext.Provider>
    </FrameContext.Provider>
  );
}

/** The chat header: back (phones), the agent chip (opens the profile), Work with its needs-you count, extra actions. */
export function FrameHeader({ agent, needs = 0, onWork, workOn, actions, backHref = "/agent", onNew, menu: own = [] }: { agent: AgentDef; needs?: number; onWork?: () => void; workOn?: boolean; actions?: ReactNode; backHref?: string; onNew?: () => void; /** The ⋯ menu (calm pass: History lives here; Work is added from onWork). */ menu?: { label: string; onSelect: () => void }[] }) {
  const { openProfile, openSettings } = useFrame();
  // Every agent's ⋯ menu ends with what it watches (Settings › What I watch, this agent only).
  const menu = [...own, { label: t("What I watch"), onSelect: () => openSettings(`watch:${agent.id}`) }];
  const switcher = agentViews(agent.id).length > 0;
  const [viewNow, setView] = useAgentView();
  const viewPin = switcher && viewNow ? viewNow : undefined;
  return (
    <>
    <header data-frame-header="" className="@container flex h-14 shrink-0 items-center gap-1.5 px-2 pt-[env(safe-area-inset-top)] lg:px-3">
      {viewPin ? (
        <button type="button" aria-label={t("Back to chat")} onClick={() => setView(undefined)} className="flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-secondary-hover lg:hidden"><RiArrowLeftSLine className="size-5" aria-hidden /></button>
      ) : <a href={backHref} aria-label={t("All agents")} data-hint={t("All agents")} className="flex size-11 shrink-0 items-center justify-center rounded-lg text-foreground-icon-secondary hover:bg-background-secondary-hover lg:hidden">
        <RiArrowLeftSLine className="size-5" aria-hidden />
      </a>}
      {/* BoardUI's soft see-through pill (measured on the live page): blur + tint + sheen + a faint conic edge, no border. */}
      <span className="gtm-glass">
      <span aria-hidden className="gtm-glass-blur" /><span aria-hidden className="gtm-glass-tint" /><span aria-hidden className="gtm-glass-sheen" /><span aria-hidden className="gtm-glass-stroke" />
      <button
        type="button"
        onClick={openProfile}
        data-profile-pill=""
        className="relative z-10 flex h-[31px] min-w-0 max-w-full cursor-pointer items-center gap-2 rounded-full ps-2 pe-3 text-[13px] leading-[18px] font-medium text-text-secondary max-lg:min-h-11"
      >
        <AgentAvatar tint={agent.tint} agent={agent.id} look={agent.look} size="xs" />
        {/* The full name while it fits; the short one only when the chat is truly narrow (audit minor 9). */}
        <span className={cx("truncate", agent.short && "@max-[400px]:hidden")}>{agent.name}</span>
        {agent.short && <span className="hidden truncate @max-[400px]:inline">{agent.short}</span>}
      </button>
      </span>
      <div className="ms-auto flex items-center gap-2">
        {actions}
        {/* The bar: ⋯ only (Share had nothing behind it; it comes back with sharing). */}
        {(onWork || menu.length > 0) && (
          <Dropdown>
            <DropdownTrigger aria-label={t("More")} className={cx("flex size-6 shrink-0 cursor-pointer items-center justify-center rounded p-1 outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:size-11", workOn ? "bg-background-tertiary-default text-text-primary" : "text-foreground-icon-secondary hover:bg-background-tertiary-default")}>
              <RiMoreLine className="size-4" aria-hidden />
            </DropdownTrigger>
            <DropdownPopover aria-label={t("More")} placement="bottom end" className="w-56">
              {onWork && <DropdownItem onSelect={onWork}>{needs ? t("Work · {count} need you", { count: needs }) : t("Work")}</DropdownItem>}
              {menu.map((m) => <DropdownItem key={m.label} onSelect={onNew && m.onSelect === onNew ? () => { typeNext(); onNew(); } : m.onSelect}>{tx(m.label)}</DropdownItem>)}
            </DropdownPopover>
          </Dropdown>
        )}
        {onNew && <button type="button" aria-label={t("New chat")} data-hint={t("New chat")} onClick={onNew} className="flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-full bg-linear-to-b from-accent-500 to-accent-600 text-white lg:hidden"><RiAddLine className="size-5" aria-hidden /></button>}
      </div>
    </header>
    {switcher && <ViewTabs agent={agent} />}
    </>
  );
}

/** New chat picked from the "…" menu: as it closes, the menu hands the cursor back to its own button, so the next words
 *  typed went nowhere. That hand-back goes to the message box instead, unless the person has clicked somewhere else. */
function typeNext() {
  const stop = () => { window.clearTimeout(end); document.removeEventListener("focusin", back); document.removeEventListener("pointerdown", stop, true); };
  const back = (e: FocusEvent) => {
    if (!(e.target as HTMLElement).matches("button[aria-haspopup], button[aria-expanded]")) return;
    stop(); window.setTimeout(() => document.querySelector<HTMLElement>("#agent-composer-input")?.focus({ preventScroll: true }), 0); // ui-timer: after the menu's own focus
  };
  const end = window.setTimeout(stop, 3000); // ui-timer: a menu closes well within this, on a slow machine too
  document.addEventListener("focusin", back); document.addEventListener("pointerdown", stop, true);
}

/** The open-work tabs: they scroll sideways; the fade shows only while more tabs are hidden to the right, and the
 *  active tab (with its ✕) is always scrolled into view (QA2: the fade covered the active tab's ✕). */
function TabStrip({ activeId, children }: { activeId?: string; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);
  const measure = () => { const el = ref.current; if (el) setMore(el.scrollWidth - el.scrollLeft - el.clientWidth > 4); };
  useEffect(() => {
    const el = ref.current; if (!el) return;
    el.querySelector('[aria-selected="true"]')?.parentElement?.scrollIntoView({ block: "nearest", inline: "nearest" });
    measure(); const ro = new ResizeObserver(measure); ro.observe(el); return () => ro.disconnect();
  }, [activeId]);
  return (
    <div ref={ref} role="tablist" aria-label={t("Open work")} onScroll={measure} onKeyDown={tabKeys}
      className={cx("flex min-w-0 flex-1 items-center gap-1 overflow-x-auto [scrollbar-width:none]", more && "[mask-image:linear-gradient(to_right,black_calc(100%-24px),transparent)] pe-6")}>
      {children}
    </div>
  );
}

/** The sidebar's Library and Data links, right under Work (pattern 1), on every page that has a Work link, then
 *  Connections. */
function withLibrary(links: FrameLink[], open: () => void, connect: () => void): FrameLink[] {
  if (links.some((l) => l.label === "Library")) return links;
  const plug: FrameLink = { icon: RiPlugLine, id: "connections", label: msg("Connections"), onClick: connect };
  const at = links.findIndex((l) => l.id === "work" || /^Work\b/.test(l.label));
  const lib: FrameLink = { icon: RiBookShelfLine, label: msg("Library"), onClick: open };
  const data: FrameLink = { icon: RiDatabase2Line, label: msg("Data warehouse"), href: "/agent/data" };
  return at < 0 ? [lib, data, plug, ...links] : [...links.slice(0, at + 1), lib, data, plug, ...links.slice(at + 1)];
}

/** The agent's own screens as a row of quiet text tabs under the chat header (was a menu behind the name
 *  pill's arrow): Chat, its views, then More with the rest, what you pinned and Tools…. The Tabs recipe: grey selected,
 *  never blue, at most 4 in view. A view opens in the chat pane (?view=<id>; Back and Forward work). */
function ViewTabs({ agent }: { agent: AgentDef }) {
  const [view, setView] = useAgentView();
  // A flow started from a view ("Write a campaign", "Plan my week") runs in the chat: go back to the chat so it shows.
  const viewRef = useRef(view); viewRef.current = view;
  const setRef = useRef(setView); setRef.current = setView;
  useEffect(() => {
    const back = () => { if (viewRef.current) setRef.current(undefined); };
    const evs = ["agent:run-flow", "agent-search:flow", "agent-search:gaps", "agent-outbound:flow", "abm:flow", "media:flow"];
    evs.forEach((e) => window.addEventListener(e, back));
    return () => evs.forEach((e) => window.removeEventListener(e, back));
  }, []);
  const list = agentViews(agent.id);
  const pins = usePins(agent.id);
  const all: { id: string; label: string }[] = [{ id: "", label: t("Chat") }, ...list.map((v) => ({ id: v.id, label: tx(v.label) }))];
  // Chat + two views in view, the rest under More, on every agent (Ads, with three views, had no More and so
  // no Tools…). More is always there: it holds Tools… even when every view fits.
  const over = all.length > 3;
  const head = over ? all.slice(0, 3) : all;
  const rest = over ? all.slice(3) : [];
  const now = view ?? "";
  const restOn = rest.find((v) => v.id === now) ?? (pins.some((p) => p.id === now) ? pins.find((p) => p.id === now) : undefined);
  const pick = (id: string) => setView(id || undefined);
  const tab = "flex h-8 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium whitespace-nowrap transition-colors outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:h-11";
  const row = "flex w-full items-center gap-2 text-[14px] leading-5";
  const icon = "size-4 shrink-0 text-foreground-icon-tertiary";
  return (
    <div data-view-tabs="" className="flex min-w-0 shrink-0 items-center gap-1 overflow-x-auto px-2 pb-1 [scrollbar-width:none] lg:px-3">
      {/* Only tabs inside the tablist (axe aria-required-children); More sits beside it. */}
      <div role="tablist" aria-label={t("{agent} screens", { agent: agent.name })} onKeyDown={tabKeys} className="flex items-center gap-1">
      {head.map((v, i) => (
        <button key={v.id || "chat"} type="button" role="tab" aria-selected={now === v.id} tabIndex={tabIndexFor(now === v.id, i === 0, head.some((h) => h.id === now))} onClick={() => pick(v.id)}
          className={cx(tab, now === v.id ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{v.label}</button>
      ))}
      </div>
        <Dropdown>
          <DropdownTrigger className={cx(tab, "gap-1", restOn ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>
            {restOn ? tx(restOn.label) : t("More")}<RiChevronDown className="size-4" aria-hidden />
          </DropdownTrigger>
          <DropdownPopover aria-label={t("More of {agent}", { agent: agent.name })} placement="bottom start" variant="compact" className="w-[220px]">
            {rest.map((v) => { const def = list.find((x) => x.id === v.id); const I = def?.icon ?? RiFileTextLine; const n = def?.count?.(); return (
              <DropdownItem key={v.id} selected={now === v.id} onSelect={() => pick(v.id)}>
                <span className={row}><I className={icon} aria-hidden /><span className="min-w-0 flex-1 truncate">{v.label}</span>{n !== undefined && n !== "" && <span className="text-[13px] text-text-tertiary tabular-nums">{n}</span>}</span>
              </DropdownItem>
            ); })}
            {pins.length > 0 && <>
              {rest.length > 0 && <DropdownDivider />}
              <span className="px-2 pt-0.5 pb-0.5 text-[12px] leading-4 font-medium text-text-tertiary">{t("Pinned")}</span>
              {pins.map((p) => (
                <DropdownItem key={p.id} selected={now === p.id} onSelect={() => pick(p.id)}>
                  <span className={cx(row, "group/pin")}><RiPushpinLine className={icon} aria-hidden /><span className="min-w-0 flex-1 truncate">{p.label}</span>
                    {/* Mouse shortcut; the keyboard and screen-reader path is the "Unpin …" item below. */}
                    <span aria-hidden="true" data-hint={t("Unpin")}
                      onClick={(e) => { e.stopPropagation(); unpinView(agent.id, p.id); if (now === p.id) setView(undefined); }}
                      className="flex size-6 items-center justify-center rounded-md text-foreground-icon-tertiary opacity-0 group-hover/pin:opacity-100 hover:bg-background-tertiary-hover [@media(hover:none)]:opacity-100"><RiUnpin className="size-3.5" aria-hidden /></span>
                  </span>
                </DropdownItem>
              ))}
              {pins.filter((p) => p.id === now).map((p) => (
                <DropdownItem key={`unpin-${p.id}`} onSelect={() => { unpinView(agent.id, p.id); setView(undefined); }}>
                  <span className={row}><RiUnpin className={icon} aria-hidden /><span className="min-w-0 flex-1 truncate">{t("Unpin {name}", { name: p.label })}</span></span>
                </DropdownItem>
              ))}
            </>}
            <DropdownDivider />
            <DropdownItem onSelect={() => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "flows:tools" }))}><span className={row}><RiHammerLine className={icon} aria-hidden />{t("Tools…")}</span></DropdownItem>
          </DropdownPopover>
        </Dropdown>
    </div>
  );
}

/** "Pin to the menu": any view shown in a panel (a table, a competitor's page, a board). */
function PinButton({ agent, open, label }: { agent: string; open: string; label: string }) {
  const pinned = useIsPinned(agent, open);
  return (
    <button type="button" aria-label={pinned ? t("Pinned to the menu") : t("Pin to the menu")} data-hint={pinned ? t("Pinned to the menu") : t("Pin to the menu")} aria-pressed={pinned}
      onClick={() => (pinned ? unpinView(agent, pinId(open)) : pinView(agent, { id: pinId(open), label, open }))}
      className="flex size-8 shrink-0 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11">
      {pinned ? <RiPushpinFill className="size-4" aria-hidden /> : <RiPushpinLine className="size-4" aria-hidden />}
    </button>
  );
}
