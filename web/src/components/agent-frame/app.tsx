"use client";
// The shared frame on demo data (Phase A): Chief of staff at /agent (the app's Home, frame Q2) and every agent that
// doesn't have its own chat yet at /agent/<agent>. Agents list from the registry, artifacts from one resolver, Settings
// as the BoardUI modal, every state from ?state=<scene>.
import { AdPages } from "./ad-pages";
import dynamic from "next/dynamic";
import { ViewSkeleton } from "@/components/agent-ui/kit";
import { LiveWeeklyReview } from "./live-weekly";
import {
  RiAppsLine, RiBarChartBoxLine, RiBuilding2Line, RiChatHistoryLine, RiFileTextLine,
  RiKanbanView2, RiLinksLine, RiListCheck3, RiPulseLine, RiSettings4Line, RiToolsLine, RiUserAddLine,
} from "@remixicon/react";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { AgentAvatar, AgentFrame, FrameHeader, greetingLine, helpLink, ProfileCard, type AgentDef, type FrameArtifact, type FrameLink } from "@/components/agent-ui/kit";
import { CardView } from "./cards";
import { CampaignRecipe, CompetitorThing } from "./patterns-demo";
import { peekView, runAction, useView } from "@/components/agent-ui/kit";
import { resolvePatternArtifact } from "@/components/agent-search/patterns";
import { agentStatus, allWork, flowsOf, session, useProfile, useSession, useTeamPill, useWork, workCounts } from "./frame-api";
import { agentOf, emptyFor, frameAgents, type AgentKey } from "./registry";
import { sceneById, type Msg, type Scene } from "./scenes";
import { FrameChat } from "./chat";
import { newChatId } from "./ask";
import { chatOwner, keepChat, lastChat, OPEN_CHAT, PastChats } from "./past-chats";
import { DraftPanel } from "./drafts";
import { SettingsModal } from "./settings";
import { Empty, Primary, Skeleton } from "./ui";
import { useFrameUrl, useThemeParam } from "./url";
import { ActivityView, BoardView, WorkView } from "./views-work";
import { Dashboard, ResultsPanel } from "./views-results";
import { liveCompany } from "./frame-api";
import { CompanyView } from "./views-company";
import { LiveSetup, SPECS } from "./live-setup";
import { LiveRun, RUNS } from "./live-jobs";
import { AddAgentView, AgentProfile, ConnectionsView, ReviewDoc, SetupView, ToolsView } from "./views-more";
import { msg, t, tx } from "@/lib/i18n";

// Proof and one ebook (proof-panels.tsx) load when first opened.
const ProofPanel = dynamic(() => import("./proof-panels").then((m) => m.ProofPanel), { loading: () => <ViewSkeleton /> });
const EbookPanel = dynamic(() => import("./proof-panels").then((m) => m.EbookPanel), { loading: () => <ViewSkeleton /> });

/** Artifact ids → what the panel shows. "kind:variant" (or "company:section:variant") opens a state. */
export function resolveFrameArtifact(id: string, expanded: boolean, _agent: AgentKey = "chief"): FrameArtifact | null {
  const [kind, a, b] = id.split(":");
  switch (kind) {
    case "work": return { id, label: t("Work"), icon: RiListCheck3, content: <WorkView variant={a} />, wide: true, bleed: a === "board" };
    case "board": return { id, label: t("Board"), icon: RiKanbanView2, content: <BoardView variant={a} />, wide: true, bleed: true };
    // Live: the dashboard, on the company's own numbers (the small panel is the demo's fixed figures).
    // Live: the dashboard's "connect your tools" state; its charts and headline are the demo's fixed figures.
    case "results": return liveCompany() ? { id, label: t("Results"), icon: RiBarChartBoxLine, content: <Dashboard variant="empty" /> } : expanded
      ? { id, label: t("Results"), icon: RiBarChartBoxLine, content: <Dashboard variant={a} />, wide: true, bleed: true }
      : { id, label: t("Results"), icon: RiBarChartBoxLine, content: <ResultsPanel variant={a} /> };
    case "activity": return { id, label: t("Activity"), icon: RiPulseLine, content: <ActivityView variant={a} />, wide: true };
    case "company": return { id, label: tx(({ brain: msg("Company brain"), brand: msg("Brand"), icps: "ICPs", competitors: msg("Competitors"), knowledge: msg("Knowledge"), style: msg("Style"), memory: msg("Memory") } as Record<string, string>)[a ?? "brain"] ?? "Company brain"), icon: RiBuilding2Line, content: <CompanyView key={id} section={a} variant={b} />, wide: a === "knowledge" };
    case "connections": return { id, label: t("Connections"), icon: RiLinksLine, content: <ConnectionsView variant={a} />, wide: true };
    // Live: the company's own weekly review (Mondays, chief.weekly); the demo keeps its sample.
    case "review": return { id, label: t("Weekly review"), icon: RiFileTextLine, content: liveCompany() ? <LiveWeeklyReview /> : <ReviewDoc variant={a} />, wide: true, bleed: false };
    case "tools": return { id, label: t("Tools"), icon: RiToolsLine, content: <ToolsView key={id} variant={a} /> };
    case "setup": return { id, label: t("Setup"), icon: RiAppsLine, content: <SetupView step={Number(a ?? 4)} /> };
    case "add-agent": return { id, label: t("Add an agent"), icon: RiUserAddLine, content: <AddAgentView /> };
    // Past chats with this agent: reopen, rename, archive, delete.
    case "chats": return { id, label: t("Past chats"), icon: RiChatHistoryLine, content: <PastChats agent={_agent} /> };
    // Work the AI wrote in a chat and saved (save_draft); "draft" alone lists every draft.
    case "draft": case "drafts": return { id, label: t("Drafts"), icon: RiFileTextLine, content: <DraftPanel id={a} />, wide: true };
    // A real company's set-up part by id (setup-form:pr.topics), from any agent's chat.
    // A real company's next step and its results by id (run:outbound.find), from any agent's chat.
    case "run": return a && RUNS[a] ? { id, label: RUNS[a]!, icon: RiAppsLine, content: <LiveRun id={a} /> } : null;
    case "setup-form": return a && SPECS[a] ? { id, label: SPECS[a]!.title, icon: RiAppsLine, content: <LiveSetup id={a} /> } : null;
    // Shared patterns on demo data (pattern 4 a thing's page, pattern 7 recipe editor).
    // A competitor's page from anywhere (Library › Competitors): Search's own page when it's a domain.
    // Live: a competitor named by its short name (Library) opens its own page by domain.
    // No competitor named (a blank "Competitor" panel): the competitors list instead.
    case "thing": if (liveCompany() && !a) return resolveFrameArtifact("company:competitors", expanded, _agent);
      if (liveCompany() && a && !a.includes(".")) { const dom = peekView("frame.competitors")?.rows.find((c) => c.slug === a)?.domain; return dom ? resolvePatternArtifact(`thing:${dom}${b ? `:${b}` : ""}`) : null; }
      return a?.includes(".") ? resolvePatternArtifact(id) : { id, label: peekView("frame.competitors")?.rows.find((c) => c.slug === a)?.name ?? t("Competitor"), icon: RiBuilding2Line, content: <CompetitorThing key={id} slug={a} />, wide: true };
    // Proof: case studies, ebooks and white papers (Company › Proof), and one ebook's editor with its editions.
    // Ads › Pages for ad groups: one agreed structure, a page per ad group, approve and publish.
    case "ad-pages": return { id, label: t("Pages for ad groups"), icon: RiFileTextLine, content: <AdPages />, wide: true };
    case "proof": return { id, label: t("Proof library"), icon: RiFileTextLine, content: <ProofPanel key={id} />, wide: true };
    case "ebook": return a && /^[\w-]{3,60}$/.test(a) ? { id, label: t("Ebook"), icon: RiFileTextLine, content: <EbookPanel key={id} id={a} />, wide: true } : null;
    case "recipe": return { id, label: t("Campaign"), icon: RiFileTextLine, content: <CampaignRecipe />, wide: true, bleed: true };
    default: return null;
  }
}

// Calm pass: one short sentence from the kit (the time-of-day word follows the clock; the demo stays on a morning).
const greet = (first: string, n = 0) => greetingLine(first, n);

function chiefGreeting(scene?: Scene, brief?: string, welcome?: { on: boolean; waiting: boolean; role?: string; chat?: string; note?: string }): Msg[] {
  const first = scene?.role === "editor" ? "Marcus" : scene?.role === "viewer" ? "Priya" : session().me.first;
  const HOME_GREETING = greet(first);
  const g = scene?.greeting ?? (scene ? "short" : "home");
  if (g === "fresh") return [{ from: "chief", say: t("What should we work on?"), card: { k: "suggest", items: [t("What needs me today?"), t("How are we doing this quarter?"), t("Refresh the pages losing clicks")] } }];
  if (g === "none") return [];
  if (g === "loading") return [{ from: "chief", card: { k: "skeleton" } }, { from: "chief", card: { k: "hear", text: t("Still loading…") } }];
  if (g === "short") return [{ from: "chief", say: HOME_GREETING }];
  // A real company's first open: the Chief of staff's welcome questions until they're done or skipped.
  if (!scene && liveCompany() && welcome?.on) return [{ from: "chief", card: { k: "first-run", chat: welcome.chat } }];
  if (!scene && liveCompany() && welcome?.waiting) return [{ from: "chief", card: { k: "skeleton" } }];
  // A new company (nothing waiting, nothing ever run): the first jobs, never a bare hello with no next step.
  const w = workCounts();
  // A real company gets the Chief's first message instead of cards: where it would start and
  // why, or which tools to connect first. The demo keeps its cards.
  if (!scene && w && !w.needs && !w.running && !w.done) return liveCompany()
    ? [{ from: "chief", say: welcome?.note ? `${greet(first)}\n\n${welcome.note}` : `${greet(first)} ${t("Where should we start?")}` }]
    : [{ from: "chief", say: `${greet(first)} ${t("Where should we start?")}`, card: { k: "closest", flows: ["search", "outbound", "linkedin"].map((k) => flowsOf(k)[0]?.id).filter((x): x is string => !!x), line: t("Start something") } }];
  // The morning brief and "For today" live on the Dashboard and in the menu bar, never in a chat: a new chat opens with one line, the time of day's greeting and, only when something needs the person,
  // how many. A demo scene keeps Needs you.
  void brief;
  if (scene) return [{ from: "chief", say: greet(first, workCounts()?.needs ?? 0), card: { k: "needs" } }];
  return [{ from: "chief", say: greet(first, workCounts()?.needs ?? 0) }];
}

export function FrameApp({ agent = "chief", home = false, page }: { agent?: AgentKey; home?: boolean; /** Main area shows this instead of the chat (Playbooks). */ page?: ReactNode }) {
  const router = useRouter();
  const sp = useSearchParams();
  useThemeParam();
  const scene = sceneById(sp?.get("state"));
  const [state, setState] = useFrameUrl();
  const [settings, setSettings] = useState<string | null>(scene?.settings ?? null);
  // A link to a Settings section (a suggestion card, the menu bar panel, a page opened with ?settings=): open it once the
  // page has drawn. Opened during the first render, the dialog's hide-the-page step ran while the page was still
  // loading and marked the whole page, the dialog too, as not clickable.
  const urlSettings = sp?.get("settings") ?? null;
  useEffect(() => {
    if (!urlSettings) return;
    const id = requestAnimationFrame(() => setSettings(urlSettings));
    return () => cancelAnimationFrame(id);
  }, [urlSettings]);
  const [chatKey, setChatKey] = useState(0);
  // The chat on screen: the last one open with this agent on this computer (a reload, a restart, coming back), a new
  // one on New chat, or a past one picked from Past chats. A demo state (?state=) always starts fresh.
  const [chat, setChat] = useState(() => { const id = typeof window !== "undefined" && !scene ? lastChat(agent) : null; return id ? { id, reopened: true } : { id: newChatId(), reopened: false }; });
  // The kept chat is this company's and person's: read again once the session is in.
  const owner = useView("frame.session").data ? chatOwner() : "";
  // Another company or person signed in: never the last person's chat id.
  const wasOwner = useRef(owner);
  useEffect(() => {
    const switched = !!wasOwner.current && wasOwner.current !== owner; wasOwner.current = owner;
    const id = scene ? null : lastChat(agent);
    setChat((c) => (id ? (c.id === id ? c : { id, reopened: true }) : c.reopened || switched ? { id: newChatId(), reopened: false } : c));
  }, [agent, scene, owner]);
  // A past chat picked in Past chats opens here (past-chats.tsx).
  useEffect(() => {
    const on = (e: Event) => { const d = (e as CustomEvent<{ agent: string; id: string }>).detail; if (d?.agent === agent) { setFresh(null); setChat({ id: d.id, reopened: true }); } };
    window.addEventListener(OPEN_CHAT, on);
    return () => window.removeEventListener(OPEN_CHAT, on);
  }, [agent]);
  // A teammate sees only the agents their role opens (Marcus, a sales rep: LinkedIn and Outbound to edit, ABM to view; Priya, view only: everything read-only).
  const agents: AgentDef[] = useMemo(() => frameAgents(scene?.agents ?? {}).filter((a) => scene?.role !== "editor" || ["chief", "linkedin", "outbound", "abm"].includes(a.id)), [scene]);
  const me = agents.find((a) => a.id === agent)!;
  const { company: COMPANY } = useSession();
  const sessionLoaded = !!useView("frame.session").data;
  const chiefProfile = useProfile("chief");
  useWork(); // the opening follows the Work counts once they arrive
  const teamPill = useTeamPill(scene?.role === "editor" ? "marcus@fernway.io" : scene?.role === "viewer" ? "priya@fernway.io" : undefined);
  const allNeeds = workCounts()?.needs ?? 0;
  const needs = agent === "chief" ? allNeeds : me.needs ?? 0;
  // A new chat (the + menu, or ?state=fresh): empty and centred until the first message. "group" = every agent in one chat.
  const [fresh, setFresh] = useState<"chat" | "group" | null>(sp?.get("new") === "group" ? "group" : scene?.greeting === "fresh" ? "chat" : null);

  const brief = useView("chief.brief").data?.summary.text;
  // A real company's welcome: saved as the Chief of staff's set-up part chief.welcome.
  const welcomeView = useView("frame.setup", { agent: "chief", part: "welcome" });
  const welcomeValue = (welcomeView.data?.summary as { value?: { done?: boolean; started?: boolean; role?: string; goalKind?: string } | null } | undefined)?.value;
  const welcomeDone: boolean | undefined = welcomeView.error ? true : welcomeView.data === undefined ? undefined : !!welcomeValue?.done;
  const welcomeRole = welcomeValue?.goalKind ?? welcomeValue?.role ?? undefined;
  // Only a company with no website yet gets it (companies set up before it existed never do), and once it shows it stays
  // until finished or skipped, so saving the website mid-way or finishing doesn't swap it for the usual opening.
  const [welcomeOn, setWelcomeOn] = useState(false);
  // Started is saved at once, so a reload half-way (the website already saved) brings the rest of the questions back.
  useEffect(() => {
    if (!liveCompany() || welcomeDone !== false || !sessionLoaded) return;
    if (welcomeValue?.started) setWelcomeOn(true);
    else if (!COMPANY.site) { setWelcomeOn(true); void runAction("frame.saveSetup", { agent: "chief", part: "welcome", value: { done: false, started: true, at: new Date().toISOString() } }).catch(() => {}); }
  }, [welcomeDone, sessionLoaded, COMPANY.site, welcomeValue?.started]);
  // A company set up with nothing run yet, in a chat that isn't the first one: the same first message, read fresh.
  const wc = workCounts();
  const noWork = agent === "chief" && !scene && !!liveCompany() && welcomeDone === true && !!wc && !wc.needs && !wc.running && !wc.done;
  const [firstNote, setFirstNote] = useState<string | undefined>(undefined);
  useEffect(() => {
    if (!noWork || firstNote !== undefined) return;
    runAction("chief.firstNote", { post: false }).then((r) => setFirstNote(r.text), () => setFirstNote(""));
  }, [noWork]);   // eslint-disable-line react-hooks/exhaustive-deps
  if (scene?.full === "paused") return <FullFrame title={t("{company}'s workspace is paused.", { company: COMPANY.name })} line={t("Nothing runs. Contact your GTM Engineers team.")} action={<Primary label={t("Contact your GTM Engineers team")} href="mailto:hello@gtmengineers.si" />} />;
  if (scene?.full === "loading") return <LoadingFrame />;

  const links: FrameLink[] = [
    // One count, on Work only: no dots on the faces.
    { icon: RiListCheck3, id: "work", label: allNeeds ? t("Work · {count}", { count: allNeeds }) : t("Work"), onClick: () => (page ? router.push("/agent?open=work") : open("work")) },
    // Help, the same on every agent (kit helpLink).
    helpLink((h) => router.push(h), !page && agent === "chief"),
    { icon: RiSettings4Line, label: msg("Settings"), onClick: () => setSettings("account") },
  ];
  const open = (id: string) => setState({ open: state.open.includes(id) ? state.open : [...state.open, id].slice(-4), active: id, expanded: false, profile: false }, state.open.length ? "replace" : "push");
  const workOn = state.open.includes("work") && (state.active ?? state.open.at(-1)) === "work";
  const greeting: Msg[] = agent === "chief" ? chiefGreeting(scene, brief, { on: welcomeOn, waiting: welcomeDone === undefined || !sessionLoaded, role: welcomeRole, chat: chat.id, note: firstNote }) : agentGreeting(agent);
  const startNew = (kind: "chat" | "group") => { keepChat(agent, null); setChat({ id: newChatId(), reopened: false }); setFresh(kind); setChatKey((k) => k + 1); setState({ open: [], expanded: false, profile: false }, "replace"); window.history.replaceState(null, "", window.location.pathname); };
  const newChat = () => startNew("chat");
  const pastChats = () => open("chats");
  const empty = fresh === "group"
    ? { title: t("Group chat. Who should we bring in?"), line: t("Ask anything and the right agents answer here together."), faces: agents.filter((a) => !a.off).slice(0, 4) }
    : fresh ? emptyFor(agent) : undefined;
  return (
    <AgentFrame
      agents={agents}
      agent={me}
      home={!page && home && !scene && !state.open.length && !state.profile}
      page={page}
      state={state}
      onState={setState}
      resolve={(id) => resolveFrameArtifact(id, state.expanded, agent)}
      profile={agent === "chief" ? (chiefProfile ? <ProfileCard agent={me} spec={chiefProfile} /> : null) : <AgentProfile agent={agent} />}
      onNew={newChat}
      onAddAgent={() => open("add-agent")}
      onGroupChat={() => startNew("group")}
      onSettings={(tab) => setSettings(tab)}
      links={links}
      team={teamPill}
      header={
        <FrameHeader
          agent={me} needs={needs} onNew={newChat} workOn={workOn}
          onWork={() => setState(workOn ? { ...state, open: state.open.filter((x) => x !== "work"), active: undefined } : { open: state.open.includes("work") ? state.open : [...state.open, "work"], active: "work", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push")}
          menu={[{ label: msg("New chat"), onSelect: newChat }, ...(page ? [] : [{ label: msg("Past chats"), onSelect: pastChats }])]}
        />
      }
      overlay={<><SettingsModal key={settings ?? "closed"} open={!!settings} initial={settings ?? "account"} onClose={() => setSettings(null)} /></>}
      center={
        <>
          {scene?.role && <div className="mx-auto w-full max-w-[860px] px-3 pt-1 lg:px-6"><ViewBanner text={scene.role === "viewer" ? t("Signed in as Priya (view only)") : t("Signed in as Marcus (sales rep · edits LinkedIn and Outbound · Jordan approves)")} /></div>}
          <FrameChat key={`${scene?.id ?? "home"}-${chatKey}-${chat.id}`} agent={agent} chatId={chat.id} reopened={chat.reopened} scene={scene} greeting={fresh ? [] : greeting} empty={empty} />
        </>
      }
    />
  );
}

function ViewBanner({ text }: { text: string }) {
  return <p className="rounded-xl bg-background-tertiary-default px-3 py-2 text-center text-body-2-medium text-text-secondary">{text}</p>;
}

function agentGreeting(agent: AgentKey): Msg[] {
  const a = agentOf(agent)!;
  if (a.demo.off === "Locked") return [{ from: agent, say: t("{agent} is locked for your workspace.", { agent: a.name }), card: { k: "decide", title: t("Ask for access"), line: `${a.does.join(". ")}. ${a.start}.`, primary: t("Ask for access"), result: t("Asked. Your GTM Engineers team will reply.") }, face: "off" }];
  const ME = session().me;
  if (a.demo.off) return [{ from: agent, say: `${greet(ME.first)} ${a.does[0]}.`, card: { k: "decide", title: t("Set up {agent}", { agent: a.name }), line: t("It asks for your account when you push a first draft. Nothing spends without your yes."), price: a.start, primary: t("Set up {agent}", { agent: a.name }), result: t("Set up · first draft next") }, face: "off" }];
  const msgs: Msg[] = [{ from: agent, say: `${greet(ME.first)} ${a.does[0]}; ${a.does[1].toLowerCase()}.`, card: { k: "closest", flows: a.flows.map((f) => f.id), line: t("Start something") } }];
  if (a.demo.stopped) msgs.push({ from: agent, card: { k: "stop", from: agent, job: "posting", reason: t("LinkedIn signed out · 2 posts held."), fix: t("Reconnect LinkedIn"), fixPrice: undefined }, face: "stopped" });
  if (agentStatus(agent)?.needs) msgs.push({ from: agent, card: { k: "needs", ids: allWork().filter((w) => w.agent === agent && w.group === "needs").map((w) => w.id), more: 0 }, face: "needs" });
  if (a.demo.running) msgs.push({ from: agent, card: { k: "flow", from: agent, name: a.flows[0]!.name, steps: a.flows[0]!.steps.map((s, i) => ({ ...s, s: i === 0 ? "done" : i === 1 ? "now" : undefined })), line: t("Reading signals · 41 of 60…") }, face: "thinking" });
  if (a.demo.waiting) msgs.push({ from: agent, card: { k: "decide", from: agent, title: t("Sent to Jordan to approve: Legal-ops sequence"), line: a.demo.waiting, primary: t("Remind Jordan"), secondary: t("Take it back"), result: t("Reminded Jordan") }, face: "waiting" });
  msgs.push({ from: agent, card: { k: "hear", text: t("{agent}'s own chat is being built next. Flows here are previews on demo data.", { agent: a.name }) } });
  return msgs;
}

/** Full-frame notice (company paused): the frame's own surface, one blob, one line, one button. */
function FullFrame({ title, line, action }: { title: string; line: string; action?: ReactNode }) {
  return <div className="flex h-dvh w-full items-center justify-center bg-background-full p-4"><div className="w-full max-w-[460px] rounded-3xl bg-background-primary-default shadow-xs"><Empty state="off" title={title} line={line} action={action} /></div></div>;
}

/** First paint: frame shapes + skeleton rows; agent rows show blobs with no status line (§0.2 Loading). */
function LoadingFrame() {
  const agents = frameAgents({}, false);
  return (
    <div className="gtm-agent flex h-dvh w-full overflow-hidden bg-background-full lg:gap-4 lg:p-3">
      <aside className="hidden h-full w-[260px] shrink-0 flex-col gap-3 rounded-3xl border border-border-button-white bg-background-secondary-default p-3 shadow-sidebar lg:flex">
        <div className="flex gap-2">{[0, 1, 2].map((i) => <span key={i} className="h-11 flex-1 rounded-full bg-background-tertiary-default" />)}</div>
        {agents.map((a) => <div key={a.id} className="flex min-h-14 items-center gap-3 px-2"><AgentAvatar tint={a.tint} size="sm" /><span className="text-body-medium text-text-primary">{tx(a.name)}</span></div>)}
      </aside>
      <main className="flex min-w-0 flex-1 flex-col justify-end gap-3 bg-background-secondary-default p-4 lg:rounded-3xl">
        <div className="mx-auto flex w-full max-w-[820px] flex-col gap-3"><span className="h-11 w-2/3 animate-pulse rounded-3xl bg-background-tertiary-default motion-reduce:animate-none" /><Skeleton rows={3} /><span className="h-28 rounded-3xl bg-background-primary-default" /></div>
      </main>
    </div>
  );
}

export { CardView };
