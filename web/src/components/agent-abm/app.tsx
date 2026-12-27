"use client";
import { t } from "@/lib/i18n";

// ABM in the shared chat-first frame (Phase A, phase-a/abm/flows.md): agents left (from the frame's registry), ABM's
// chat in the middle, artifacts on the right (one resolver below), every state from ?state=<scene>. Demo data only.
import {
  RiAdvertisementLine, RiBarChartBoxLine, RiBuilding2Line, RiCalendarCheckLine, RiFileTextLine, RiFlowChart,
  RiGiftLine, RiGlobalLine, RiGroupLine, RiHistoryLine, RiLayoutLine, RiListCheck3, RiMailLine, RiNotification3Line, RiPulseLine, RiRoadMapLine,
  RiSettings4Line, RiSlideshowLine, RiTableLine, RiUserLine, RiChatHistoryLine,
} from "@remixicon/react";
import { useSearchParams, useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { AgentFrame, FrameHeader, peekView, ProfileCard, type AgentDef, type FrameArtifact, type FrameLink, helpLink } from "@/components/agent-ui/kit";
import { frameAgents } from "@/components/agent-frame/registry";
import { useTeamPill, workLabel } from "@/components/agent-frame/frame-api";
import { SettingsModal } from "@/components/agent-frame/settings";
import { useFrameUrl, useThemeParam } from "@/components/agent-frame/url";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { AbmChat, greetingFor, liveGreetingFor } from "./chat";
import { useHome, useWork } from "./use-abm";
import { GroupThing, PlayThing } from "./things";
import { abmScene, abmSceneHref, ABM_SCENES } from "./scenes";
import { AccountView, AccountsView, BgLarge, BriefView, BuyingGroupView, ChangesView, CompareView, PeopleView, PersonView, SignalsView } from "./views-accounts";
import { CandidatesView, FirstRunView, GoalView, IcpBench, IcpView, MappingView, PlanView, PlaysView, PlayView, RepickView, SampleView } from "./views-plan";
import { AdMaker, AdsByAccount, AdsView, EmailsView, GiftView, HandoffView, LpEditor, LpPick, LpView } from "./views-reach";
import { AbmFlowsView, AbmWorkView, HistoryView, MondayView, NotifyView, ResultsView, ScoringView, VisitsView } from "./views-track";
import { liveAbmArtifact } from "./live-resolve";
import { PastChats, useOnOpenChat } from "@/components/agent-frame/past-chats";

const runFlow = (id: string) => window.dispatchEvent(new CustomEvent("abm:flow", { detail: id }));

/** Artifact ids → what the right panel shows. "kind:variant" opens a state; accounts and buying groups take an id. */
export function resolveAbm(id: string): FrameArtifact | null {
  // A signed-in company: its own accounts, plays, hand-offs, review, gifts, pages and ads (live-resolve.tsx).
  const real = liveAbmArtifact(id); if (real) return real;
  const [kind, a, b] = id.split(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: React.ReactNode, wide = false, bleed = false): FrameArtifact => ({ id, label, icon, content, wide, bleed });
  switch (kind) {
    case "work": return art(t("Work"), RiListCheck3, <AbmWorkView key={id} variant={a} />, true);
    case "flows": return art(t("Plays"), RiFlowChart, <AbmFlowsView onRun={runFlow} />);
    case "notify": return art(t("Notifications"), RiNotification3Line, <NotifyView />);
    case "sample": return { ...art(t("Sample plan"), RiFileTextLine, <SampleView />, true, true), label: t("Sample plan") };
    case "icp": return art("ICP", RiUserLine, <IcpView key={id} variant={a} />);
    case "icp-bench": return art(t("ICP workbench"), RiUserLine, <IcpBench key={id} variant={a} />, true);
    case "candidates": return art(t("Candidates"), RiTableLine, <CandidatesView key={id} variant={a} />, true);
    case "mapping": return art(t("Column mapping"), RiTableLine, <MappingView key={id} variant={a} />);
    case "accounts": return art(a === "tiers" ? t("Tier board") : t("Accounts"), RiTableLine, <AccountsView key={id} variant={a} />, true, a === "tiers");
    case "goal": return art(t("Goal"), RiRoadMapLine, <GoalView key={id} variant={a} />);
    case "plan": return art(t("Account plan"), RiFileTextLine, <PlanView key={id} variant={a} />, true, true);
    case "first-run": return art(t("First run"), RiPulseLine, <FirstRunView key={id} variant={a} />);
    case "plays": return art(t("Plays"), RiSlideshowLine, <PlaysView />);
    case "play": return art(t("Play"), RiSlideshowLine, <PlayView />, true);
    case "repick": return art(t("Re-pick"), RiTableLine, <RepickView />);
    case "account": return art(acctLabel(a), RiBuilding2Line, <AccountView key={id} id={a ?? "brightwell"} variant={b} />, true);
    case "brief": return art(t("Account brief"), RiFileTextLine, <BriefView key={id} variant={b} />, true, true);
    case "compare": return art(t("Compare"), RiBuilding2Line, <CompareView />, true);
    case "playpage": return art(peekView("abm.plays")?.rows.find((x) => x.id === a)?.play ?? t("Play"), RiSlideshowLine, <PlayThing key={id} id={a ?? "w1"} />, true);
    case "group": return art(t("{value} buying group", { value: acctLabel(a) }), RiGroupLine, <GroupThing key={id} id={a ?? "brightwell"} />, true);
    case "bg": return art(t("Buying group"), RiGroupLine, <BuyingGroupView key={id} id={a ?? "brightwell"} variant={b} />, true);
    case "bg-large": return art(t("Buying group"), RiGroupLine, <BgLarge />, true);
    case "people": return art(t("People"), RiGroupLine, <PeopleView />, true);
    case "person": return art("Elena Ortiz", RiUserLine, <PersonView />);
    case "signals": return art(t("Signals"), RiPulseLine, <SignalsView key={id} variant={a} />, true);
    case "changes": return art(t("Stage changes"), RiPulseLine, <ChangesView />, true);
    case "admaker": return art(t("Ad maker"), RiAdvertisementLine, <AdMaker key={id} step={a} variant={b} />, true, true);
    case "ads": return art(t("Ads"), RiAdvertisementLine, <AdsView key={id} variant={a} />);
    case "ads-by-account": return art(t("Ads by account"), RiAdvertisementLine, <AdsByAccount key={id} />, true);
    case "lp-pick": return art(t("Pick a look"), RiLayoutLine, <LpPick key={id} variant={a} />, true);
    case "lp": return art(t("Landing page"), RiLayoutLine, <LpView key={id} variant={a} />, true);
    case "lp-editor": return art(t("Page editor"), RiLayoutLine, <LpEditor key={id} variant={a} />, true, true);
    case "handoff": return art(t("Hand-off brief"), RiFileTextLine, <HandoffView key={id} variant={a} />, true, true);
    case "emails": return art(t("Rep emails"), RiMailLine, <EmailsView key={id} variant={a} />, true);
    case "gift": return art(t("Gift"), RiGiftLine, <GiftView key={id} variant={a} />);
    case "monday": return art(t("Monday review"), RiCalendarCheckLine, <MondayView key={id} variant={a} />);
    case "results": return art(t("Results"), RiBarChartBoxLine, <ResultsView key={id} variant={a} />, true, false);
    case "scoring": return art(t("Scoring & stages"), RiBarChartBoxLine, <ScoringView key={id} variant={a} />, true);
    case "history": return art(t("History"), RiHistoryLine, <HistoryView threads={THREADS.map(([textValue, st, when]) => ({ t: textValue, when, href: abmSceneHref(ABM_SCENES.find((x) => x.id === st)!) }))} />);
    case "visits": return art(t("Website visits"), RiGlobalLine, <VisitsView key={id} variant={a} />);
    // Past chats with ABM, as the Chief and Search have.
    case "chats": return art(t("Past chats"), RiChatHistoryLine, <PastChats agent="abm" />);
    default: return null;
  }
}
const acctLabel = (id?: string) => ({ brightwell: "Brightwell", ardent: "Ardent", orchard: "Orchard Lane", bayview: "Bayview", cedar: "Cedar Ridge", harbor: "Harbor Point", meridian: "Meridian", willow: "Willow Creek" } as Record<string, string>)[id ?? ""] ?? "Account";

const THREADS: [string, string, string][] = // data-ok: the demo states' chat threads (gallery links)
  [["Monday review · Dec 7", "monday-1", "Today"], ["Brightwell", "handoff-send", "Today"], ["Tier 1 ads", "ads-draft", "Fri"], ["Brightwell page", "lp-ready", "Thu"], ["Q1 plan", "plan-5", "Dec 4"], ["Set up ABM", "setup-done", "Dec 1"]];

export function AbmApp() {
  const router = useRouter();
  const sp = useSearchParams();
  useThemeParam();
  // A signed-in company never opens the demo's scenes (their threads name made-up accounts); only a new chat.
  const live = !!liveCompany();
  const scene = live ? (sp?.get("state") === "new-chat" ? abmScene("new-chat") : undefined) : abmScene(sp?.get("state"));
  const teamPill = useTeamPill(scene?.role === "viewer" ? "dev@fernway.io" : undefined);
  const [state, setState] = useFrameUrl();
  const [settings, setSettings] = useState<string | null>(sp?.get("settings") ?? null);
  const [chatKey, setChatKey] = useState(0);
  // ?state=<id> alone opens the scene's panels too (the gallery passes them explicitly).
  useEffect(() => {
    if (!scene || sp?.get("open") || sp?.get("profile")) return;
    if (scene.open?.length || scene.profile) setState({ open: scene.open ?? [], active: scene.open?.at(-1), expanded: !!scene.x, profile: !!scene.profile }, "replace");
  }, [scene?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { const f = () => setState({ ...state, profile: true }, "push"); window.addEventListener("abm:profile", f); return () => window.removeEventListener("abm:profile", f); });

  // One source for the counts: when the state opens Work, the agent row and the Work icon read the same rows.
  const workId = scene?.open?.find((x) => x.startsWith("work"));
  const { summary: home } = useHome();
  const { summary: ws } = useWork(workId?.split(":")[1]);
  const fromWork = workId && ws ? { needs: ws.needs, running: ws.running } : {};
  const ABM_PROFILE = home?.profile;
  const row = { needs: home?.needs, running: home?.running, stopped: undefined, waiting: undefined, ...(scene?.greeting === "fresh" ? { line: t("Set up ABM") } : {}), ...(scene?.row ?? {}), ...fromWork };
  const agents: AgentDef[] = useMemo(() => frameAgents({ abm: row }), [scene?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const me = agents.find((a) => a.id === "abm")!;
  // Calm pass: Work, Support, Settings (Appearance lives in Settings).
  const links: FrameLink[] = [
    { icon: RiListCheck3, label: workLabel(), onClick: () => setState({ open: [...state.open.filter((x) => !x.startsWith("work")), "work"], active: "work", expanded: false, profile: false }, "push") },
    helpLink((h) => router.push(h)),
    { icon: RiSettings4Line, label: t("Settings"), onClick: () => setSettings("account") },
  ];
  const workOn = state.open.includes("work") && (state.active ?? state.open.at(-1))?.startsWith("work");
  // A past chat opened: out of New chat, so the chat it shows is the one picked (useKeptChat reopens it).
  useOnOpenChat("abm", () => { setChatKey(0); if (sp?.get("state") === "new-chat") window.history.replaceState(null, "", "/agent/abm"); });
  const newChat = () => { setChatKey((k) => k + 1); window.history.replaceState(null, "", "/agent/abm?state=new-chat"); setState({ open: [], expanded: false, profile: false }, "replace"); };
  const greeting = live ? liveGreetingFor(home?.me.first, chatKey > 0 || scene?.id === "new-chat") : greetingFor(chatKey ? "new" : scene ? (scene.greeting ?? (scene.msgs?.length ? "none" : "home")) : "home", { first: home?.me.first, needs: home?.needs, running: home?.running });
  const viewer = scene?.role === "viewer";
  return (
    <AgentFrame
      agents={agents}
      agent={me}
      state={state}
      onState={setState}
      resolve={resolveAbm}
      profile={ABM_PROFILE ? <ProfileCard agent={me} spec={viewer ? { ...ABM_PROFILE, readOnly: true, notice: t("View only · Sarah changes ABM") } : ABM_PROFILE} /> : null}
      onNew={newChat}
      links={links}
      team={teamPill}
      header={
        <FrameHeader
          agent={me} needs={row.needs ?? 0} onNew={newChat} workOn={workOn}
          onWork={() => setState(workOn ? { ...state, open: state.open.filter((x) => !x.startsWith("work")), active: undefined } : { open: [...state.open.filter((x) => !x.startsWith("work")), "work"], active: "work", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push")}
          menu={[...(live ? [] : [{ label: t("History"), onSelect: () => setState({ open: [...state.open.filter((x) => x !== "history"), "history"], active: "history", expanded: false, profile: false }, "push") }]), { label: t("New chat"), onSelect: newChat }, ...(live ? [{ label: t("Past chats"), onSelect: () => setState({ open: [...state.open.filter((x) => x !== "chats"), "chats"], active: "chats", expanded: false, profile: false }, "push") }] : [])]}
        />
      }
      overlay={<SettingsModal key={settings ?? "closed"} open={!!settings} initial={settings ?? "account"} onClose={() => setSettings(null)} />}
      center={<AbmChat key={`${scene?.id ?? "home"}-${chatKey}`} scene={scene} greeting={greeting} role={viewer ? t("Signed in as Dev (view only)") : undefined} empty={!viewer && (chatKey > 0 || scene?.greeting === "new")} fresh={chatKey > 0} />}
    />
  );
}


