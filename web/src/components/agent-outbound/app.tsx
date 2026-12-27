"use client";
import { t } from "@/lib/i18n";
// Outbound in the shared chat-first frame (Phase A, demo data): agents list from the shared registry, the Outbound chat
// in the middle, Outbound's artifacts on the right (one resolver), every state from ?state=<scene> (scenes.ts).
import {
  RiBarChartBoxLine, RiBuilding2Line, RiChatSmile2Line, RiFileTextLine, RiFlowChart, 
  RiListCheck3, RiMailSendLine, RiPlayList2Line, RiSearchLine, RiSettings4Line, RiShieldUserLine, RiSparkling2Line, RiTableLine, RiCalendarLine,
  RiStackLine, RiUploadCloud2Line, RiUser3Line, RiPulseLine, RiFolder3Line, RiDatabase2Line, RiUserForbidLine, RiChatHistoryLine,
} from "@remixicon/react";
import { useSearchParams, useRouter } from "next/navigation";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { AgentFrame, FrameHeader, useFrame, ProfileCard, useView, ViewSkeleton, type AgentDef, type FrameArtifact, type FrameLink, helpLink } from "@/components/agent-ui/kit";
import { frameAgents } from "@/components/agent-frame/registry";
import { useTeamPill, useWorkLabel } from "@/components/agent-frame/frame-api";
import { SettingsModal } from "@/components/agent-frame/settings";
import { useFrameUrl, useThemeParam } from "@/components/agent-frame/url";
import { ChatCtx, type Msg } from "./cards";
import { ObChat } from "./chat";
import { obSceneById } from "./scenes";
import { ColumnView, ImportView, ListsView, ListView } from "./views-list";
import { FindView, IcpsView, NeverView, OffersView, PlanView } from "./views-find";
import { PlayView, PlaysView, SavedView } from "./views-plays";
import { CampaignView, DraftsView, MeetingsView, RepliesView } from "./views-write";
import { RecordsView, RecordView, ResultsView, SendingView } from "./views-track";
import { FlowsView, OperatorsView, WorkView } from "./views-more";
import { CAMPAIGN_NAMES, CampaignThing } from "./things";
import { liveOutboundArtifact } from "./live-resolve";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { PastChats, useOnOpenChat } from "@/components/agent-frame/past-chats";

/** Artifact ids → what the panel shows. "kind:variant" opens a state; `expanded` switches to the large view. */
export function resolveOutbound(id: string, expanded: boolean): FrameArtifact | null {
  // A signed-in company: its own lists, records, plays, drafts, replies and results (live-resolve.tsx).
  const real = liveOutboundArtifact(id); if (real) return real;
  const [kind, v] = id.split(":");
  const a = (label: string, icon: FrameArtifact["icon"], content: ReactNode, wide = true, bleed = false): FrameArtifact => ({ id, label, icon, content, wide, bleed });
  switch (kind) {
    // Past chats with Outbound, as the Chief and Search have.
    case "chats": return a(t("Past chats"), RiChatHistoryLine, <PastChats agent="outbound" />, false);
    case "work": return a(t("Work"), RiListCheck3, <WorkView variant={v} />);
    case "flows": return a(t("Plays"), RiFlowChart, <FlowsView expanded={expanded} />);
    case "list": return a(v === "huge" ? "Webinar leads Nov" : v === "carriers" ? "Mid-size carriers" : v === "heads" ? t("Legal ops heads") : "Legal ops Q1", RiTableLine, <ListView key={id} variant={v} expanded={expanded} />, true, true);
    // The list table full screen with one side panel open: table:<panel>, ":" written as "." (table:cell.p1.email).
    case "table": return a("Legal ops Q1", RiTableLine, <ListView key={id} variant={v === "huge" ? "huge" : undefined} expanded panel={v && v !== "copy" && v !== "huge" ? v.replace(/\./g, ":") : undefined} copy={v === "copy"} />, true, true);
    case "column": return a(t("Column"), RiDatabase2Line, <ColumnView key={id} variant={v} />);
    case "import": return a(t("Import"), RiUploadCloud2Line, <ImportView key={id} variant={v} />);
    case "lists": return a(t("Lists"), RiFolder3Line, <ListsView key={id} variant={v} expanded={expanded} />);
    case "find": return a(t("Find leads"), RiSearchLine, <FindView key={id} variant={v} expanded={expanded} />);
    case "plan": return a(t("List plan"), RiFileTextLine, <PlanView key={id} variant={v} expanded={expanded} />, true, expanded);
    case "icps": return a("ICPs", RiBuilding2Line, <IcpsView variant={v} />, false);
    case "offers": return a(t("Offers & proof"), RiBuilding2Line, <OffersView />, false);
    case "never": return a(t("Never contact"), RiUserForbidLine, <NeverView />, false);
    case "plays": return a(t("Plays"), RiPlayList2Line, <PlaysView key={id} variant={v} expanded={expanded} />);
    case "play": return a(t("Play"), RiPlayList2Line, <PlayView key={id} variant={v} expanded={expanded} />, true, expanded);
    case "saved": return a(t("Saved AI columns"), RiSparkling2Line, <SavedView key={id} variant={v} expanded={expanded} />);
    case "camp": return a(CAMPAIGN_NAMES[v ?? ""] ?? t("Campaign"), RiMailSendLine, <CampaignThing key={id} id={v ?? "carriers-q1"} />, true);
    case "campaign": return a(t("Campaign plan"), RiFileTextLine, <CampaignView key={id} variant={v} expanded={expanded} />, true, expanded);
    case "drafts": return a(t("Drafts"), RiMailSendLine, <DraftsView key={id} variant={v} expanded={expanded} />);
    case "replies": return a(t("Replies"), RiChatSmile2Line, <RepliesView key={id} variant={v} />);
    case "meetings": return a(t("Meetings"), RiCalendarLine, <MeetingsView key={id} variant={v} />, false);
    case "results": return a(t("Results"), RiBarChartBoxLine, <ResultsView key={id} variant={v} expanded={expanded} />);
    case "sending": return a(t("Sending health"), RiPulseLine, <SendingView key={id} variant={v} />);
    case "records": return a(t("Accounts & People"), RiStackLine, <RecordsView key={id} variant={v} expanded={expanded} />);
    case "record": return a(v === "person" ? "Anika Rao" : "Brightwell Health", RiUser3Line, <RecordView key={id} variant={v} />, false);
    // The profile is the kit's ProfileCard for every agent (one way per task).
    case "profile": return a("Outbound", RiShieldUserLine, <ObProfile key={id} agent={{ id: "outbound", name: "Outbound", tint: "purple", href: "/agent/outbound", preview: "" }} notice={v === "teammate" ? "Signed in as Jordan · Sarah changes Outbound" : v === "paused" ? t("Paused since Dec 6 · nothing sends until it's back on") : undefined} readOnly={v === "teammate"} />, false);
    case "ops": return a(t("Admin"), RiShieldUserLine, <OperatorsView key={id} variant={v} />);
    default: return null;
  }
}

/** Outbound's profile: the kit ProfileCard, filled from the profile endpoint. */
function ObProfile({ agent, notice, readOnly }: { agent: AgentDef; notice?: string; readOnly?: boolean }) {
  const spec = useView("outbound.profile").data?.summary;
  if (!spec) return <ViewSkeleton />;
  return <ProfileCard agent={agent} spec={notice || readOnly ? { ...spec, ...(readOnly ? { readOnly: true } : {}), ...(notice ? { notice } : {}) } : spec} />;
}

/** Panels outside the chat (Flows, a play card) start flows and post messages through window events. */
const panelCtx = {
  push: (m: Msg[]) => window.dispatchEvent(new CustomEvent("agent-outbound:push", { detail: m })),
  start: (id: string) => window.dispatchEvent(new CustomEvent("agent-outbound:flow", { detail: id })),
};

/** "agent-outbound:open" (a typed ask, pattern 8): open one of Outbound's panels, full screen when asked. */
function OpenListener() {
  const { openArtifact } = useFrame();
  const ref = useRef(openArtifact); ref.current = openArtifact;
  useEffect(() => { const f = (e: Event) => { const d = (e as CustomEvent<{ id: string; x?: boolean }>).detail; if (d?.id) ref.current(d.id, d.x ? { expand: true } : undefined); }; window.addEventListener("agent-outbound:open", f); return () => window.removeEventListener("agent-outbound:open", f); }, []);
  return null;
}

export function OutboundApp() {
  const router = useRouter();
  const sp = useSearchParams();
  useThemeParam();
  const scene = obSceneById(sp?.get("state"));
  const teamPill = useTeamPill(scene?.role === "rep" ? "jordan@fernway.io" : undefined);
  const [state, setState] = useFrameUrl();
  const [settings, setSettings] = useState<string | null>(null);
  const [chatKey, setChatKey] = useState(0);
  const needs = useView("outbound.work").data?.summary.needs ?? 0;
  const work = useWorkLabel();
  const agents: AgentDef[] = useMemo(() => frameAgents({
    outbound: scene?.id === "paused" || scene?.id === "autonomy-paused" ? { off: "Paused since Dec 6", needs: 0, running: 0, waiting: undefined } : { needs: scene?.id === "work-empty" ? 0 : scene?.id === "work-huge" ? 140 : needs, waiting: undefined, workHref: "/agent/outbound?open=work" },
  }), [scene, needs]);
  const me = agents.find((x) => x.id === "outbound")!;
  const links: FrameLink[] = [
    { icon: RiListCheck3, label: work, onClick: () => setState({ open: ["work"], active: "work", expanded: false, profile: false }, "push") },
    helpLink((h) => router.push(h)),
    { icon: RiSettings4Line, label: t("Settings"), onClick: () => setSettings("account") },
  ];
  const workOn = state.open.includes("work") && (state.active ?? state.open.at(-1)) === "work";
  // A past chat opened: out of New chat, so the chat it shows is the one picked (useKeptChat reopens it).
  useOnOpenChat("outbound", () => { setChatKey(0); if (sp?.get("state") === "new-chat") window.history.replaceState(null, "", window.location.pathname); });
  const newChat = () => { setChatKey((k) => k + 1); window.history.replaceState(null, "", `${window.location.pathname}?state=new-chat`); setState({ open: [], expanded: false, profile: false }, "replace"); };
  const rep = scene?.role === "rep";
  return (
    <ChatCtx.Provider value={panelCtx}>
      <AgentFrame
        agents={rep ? agents.filter((x) => ["chief", "outbound", "abm"].includes(x.id)) : agents}
        agent={me}
        state={state}
        onState={setState}
        resolve={(id) => resolveOutbound(id, state.expanded)}
        profile={<ObProfile agent={me} readOnly={rep} notice={rep ? "Signed in as Jordan · Sarah changes Outbound" : scene?.id === "autonomy-paused" ? "Paused by Jordan · nothing sends until it's back on" : undefined} />}
        onNew={newChat}
        links={links}
        team={teamPill}
        header={
          <FrameHeader
            agent={me} needs={me.needs ?? 0} onNew={newChat} workOn={workOn}
            onWork={() => setState(workOn ? { ...state, open: state.open.filter((x) => x !== "work"), active: undefined } : { open: state.open.includes("work") ? state.open : [...state.open, "work"], active: "work", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push")}
            menu={[{ label: t("New chat"), onSelect: newChat }, ...(liveCompany() ? [{ label: t("Past chats"), onSelect: () => setState({ open: [...state.open.filter((x) => x !== "chats"), "chats"], active: "chats", expanded: false, profile: false }, "push") }] : [])]}
          />
        }
        overlay={<SettingsModal key={settings ?? "closed"} open={!!settings} initial={settings ?? "account"} onClose={() => setSettings(null)} />}
        center={
          <>
            <OpenListener />
            {rep && <div className="mx-auto w-full max-w-[860px] px-3 pt-1 lg:px-6"><p className="rounded-xl bg-background-tertiary-default px-3 py-2 text-center text-body-2-medium text-text-secondary">Signed in as Jordan Lee (sales lead · own replies, meetings and drafts · no spending)</p></div>}
            <ObChat key={`${scene?.id ?? "home"}-${chatKey}`} scene={chatKey ? { id: "new", flow: "", title: "", greeting: "new" } : scene} fresh={chatKey > 0} />
          </>
        }
      />
    </ChatCtx.Provider>
  );
}
