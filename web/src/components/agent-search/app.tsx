"use client";
import { t, msg } from "@/lib/i18n";

// The Search & AI answers agent in the chat-first frame: agents left, the chat in the middle, artifacts on
// the right. Everything reads and writes the one Search store, exactly as the current screens do.
import { useSearchParams } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { AgentFrame, AgentAvatar, DEFAULT_LINKS, FrameHeader, Loaded, ProfileCard, useView, type AgentDef, type FrameState, type Tint } from "@/components/agent-ui/kit";
import { useLocked } from "./support";
import { useMyEmail, useMyName } from "./support";
import { usePrWatchAll } from "@/lib/pr-watch";
import { useLiveConnectionFlags } from "./support";
import { useLoaded, useStore } from "@/lib/store";
import { act } from "./workspace";
import { flushState } from "@/lib/state-sync";
import { can } from "@/lib/access";
import { track } from "@/lib/analytics";
import type { AgentId } from "@/lib/types";
import { isLive } from "@/lib/mode";
import type { WaitAgent } from "@/lib/waiting";
import { searchWork } from "./model";
import { resolveArtifact } from "./artifacts";
import { SearchChat, useThread } from "./chat";
import { AddMoneyHost } from "./add-money";
import { useBackFromConnect } from "./ui";
import { RiListCheck3 } from "@remixicon/react";
import { AGENTS as AGENT_REGISTRY, frameAgents } from "@/components/agent-frame/registry";
import { useThemeParam } from "@/components/agent-frame/url";
import { useTeamPill } from "@/components/agent-frame/frame-api";
import { searchSceneById, type SearchScene } from "./scenes/list";
import { seedFernway } from "./scenes/seed";
import { SceneChat } from "./scenes/chat";
import { SceneDialog } from "./scenes/views-doc";
import { ProfileVariant } from "./scenes/views-plan";
import { isLive as isServed } from "@/lib/data/api";

// The agents Search's setup and home list, from the one agent registry (names, colours, links).
const SHOWN: string[] = ["search", "abm", "outbound", "social", "newsletter", "creatives", "pr"];
export const AGENTS: { id: WaitAgent; name: string; tint: Tint; href: string }[] = AGENT_REGISTRY
  .filter((a) => a.storeId && SHOWN.includes(a.storeId))
  .map((a) => ({ id: a.storeId as WaitAgent, name: a.name, tint: a.tint as Tint, href: a.href }));

/** Search's profile card, from its endpoint. */
function SearchProfile({ agent }: { agent: AgentDef }) {
  const q = useView("search.profile");
  return <Loaded q={q}>{(d) => <ProfileCard agent={agent} spec={d.summary.profile} />}</Loaded>;
}

/** What's open on the right, kept in the address: ?open=work,page:abc&on=page:abc&x=1&profile=1. */
function useFrameUrl(): [FrameState, (n: FrameState, how?: "push" | "replace") => void] {
  const sp = useSearchParams();
  const state: FrameState = {
    open: (sp?.get("open") ?? "").split(",").filter(Boolean),
    active: sp?.get("on") ?? undefined,
    expanded: sp?.get("x") === "1",
    profile: sp?.get("profile") === "1",
  };
  const set = (n: FrameState, how: "push" | "replace" = "replace") => {
    const u = new URL(window.location.href);
    const put = (k: string, v?: string) => (v ? u.searchParams.set(k, v) : u.searchParams.delete(k));
    put("open", n.open.join(",")); put("on", n.open.length > 1 ? n.active : undefined); put("x", n.expanded && n.open.length ? "1" : undefined); put("profile", n.profile ? "1" : undefined);
    const href = u.pathname + (u.searchParams.toString() ? `?${u.searchParams.toString().replace(/%2C/g, ",").replace(/%3A/g, ":")}` : "");
    if (how === "push") window.history.pushState(null, "", href); else window.history.replaceState(null, "", href);
  };
  return [state, set];
}

/** The agents on the left: each with what needs you and what's running, from the same counts as the rest of the app. */
function useAgents(scene?: SearchScene): { agents: AgentDef[]; search: AgentDef } {
  const s = useStore(); const me = useMyEmail();
  const locked = useLocked();
  const work = useMemo(() => searchWork(s, me, act, isLive()), [s, me]);
  const running = work.filter((w) => w.group === "running").length;
  const needItems = work.filter((w) => w.group === "needs"); const needs = needItems.length;
  // One source for the agents list (coordinator, 6 Dec): every row comes from the frame registry
  // (components/agent-frame/registry.ts + sources.ts), exactly as the Chief of staff's list. Search overrides only its
  // own row: a Phase A state (?state=…) shows the registry's row plus what that state changes (scenes/list.ts); the
  // live chat shows its own store's counts, which the Chief's Work reads through searchFrameWork() (frame-work.ts).
  const storeOf = (k: string) => AGENT_REGISTRY.find((x) => x.key === k)?.storeId;
  const agents: AgentDef[] = frameAgents(scene
    ? (scene.row ? { search: { stopped: undefined, waiting: undefined, last: undefined, ...scene.row } } : {})
    : { search: { needs, running, preview: msg("Up to date"), line: needItems[0]?.title ?? (running ? t("{running} running", { running }) : t("Up to date")), stopped: undefined, waiting: undefined, last: undefined, workHref: "/agent/search?open=work" } })
    .filter((a) => { const sid = storeOf(a.id); return !sid || sid === "search" || (!locked.has(sid as WaitAgent) && can(s, sid as AgentId, "view")); })
    // A teammate state (Jordan, edit on Search and LinkedIn) shows only the agents they can open.
    .filter((a) => scene?.role !== "editor" || ["chief", "search", "linkedin"].includes(a.id));
  return { agents, search: agents.find((a) => a.id === "search") ?? agents[0]! };
}

/** Not loaded yet: a calm empty frame, no flash of the wrong thing. */
function Loading() {
  return <div role="status" aria-label={t("Loading Search")} className="flex h-dvh w-full items-center justify-center bg-background-full"><AgentAvatar tint="sky" size="md" className="motion-safe:animate-pulse" /></div>;
}

const SERVED = isServed("search.workspace");
export function SearchAgentApp({ home = false }: { home?: boolean }) {
  const s = useStore(); const loaded = useLoaded();
  // A real company has one first-time setup: the Chief of staff's (live-first-run.tsx, saved as chief.welcome).
  const welcome = useView("frame.setup", { agent: "chief", part: "welcome" });
  const welcomed = !!(welcome.data?.summary as { value?: { done?: boolean } } | undefined)?.value?.done;
  const owned = useView("frame.company").data?.summary;
  const name = useMyName();
  useLiveConnectionFlags(!!s.connections?.searchConsole);
  usePrWatchAll();
  const [state, setState] = useFrameUrl();
  const workLabel = useView("frame.work").data?.summary.label ?? msg("Work");
  useBackFromConnect();
  useThemeParam();
  // Phase A: every storyboarded state by address (scenes/list.ts), on demo data, inside the same frame.
  const scene = searchSceneById(useSearchParams()?.get("state"));
  const teamPill = useTeamPill(scene?.role === "editor" ? "jordan@fernway.io" : scene?.role === "viewer" ? "priya@fernway.io" : undefined);
  const { agents, search } = useAgents(scene);
  // Which panels people open (PostHog named step; page views and errors are captured already by instrumentation-client).
  const activePanel = (state.active ?? state.open.at(-1) ?? "").split(":")[0];
  useEffect(() => { if (activePanel) track("search_panel_opened", { panel: activePanel, expanded: state.expanded }); }, [activePanel, state.expanded]);
  const thread = useThread(s.context?.company ?? "");
  const [, rerender] = useState(0);
  // A new chat (+ menu, ⋯ › New chat): the kit's centred empty state until the first message.
  const [fresh, setFresh] = useState(false);
  // Back/forward on a phone: the address changed, so draw again (useSearchParams follows pushState too).
  useEffect(() => { const f = () => rerender((n) => n + 1); window.addEventListener("popstate", f); return () => window.removeEventListener("popstate", f); }, []);
  // Onboarding first, like every other screen.
  // A new workspace: the demo opens on the Fernway workspace like every other agent (setup stays at /agent/start);
  // live sends a new workspace to setup.
  useEffect(() => {
    if (!loaded || scene) return;
    // Demo: a new workspace, or an older demo store with no pages, opens on the Fernway workspace (Work must never be
    // empty while the sidebar and Chief show Search items).
    // Served by the server (Phase B): the company's own workspace, never the demo's.
    if (!isLive() && !SERVED) { if (s.setup !== "done" || !s.pages.length) seedFernway(); return; }
    if (s.setup === "done") return;
    // Live: Search's own five steps asked the website again in another look. Not
    // through the Chief's set-up yet: go there. Through it: Search counts as set up (nothing paid starts; the keyword
    // plan waits for its own button).
    if (isLive() && !s.onboard?.managed) {
      if (!welcome.data) return;
      // A company set up through /agent/start (it has a website) counts as welcomed.
      if (!welcomed && !owned?.company?.site) { window.location.assign("/agent"); return; }
      if (!owned) return;
      act.adoptCompany({ name: owned.company.name, site: owned.company.site, pitch: owned.company.pitch, buyers: owned.icps[0]?.name ?? owned.company.market ?? "", market: owned.company.market });
      act.finishOnboarding(); void flushState();
      return;
    }
    window.location.assign(`/agent/start${s.onboard?.managed ? "?managed=1" : ""}`);
  }, [loaded, s.setup, s.pages.length, s.onboard?.managed, scene, welcome.data, welcomed, owned]);
  if (!loaded || (s.setup !== "done" && !scene)) return <Loading />;
  // A teammate without Search access (Settings › Team): say so, like the server does (requireMember).
  if (!scene && !can(s, "search", "view")) return <div className="flex h-dvh w-full flex-col items-center justify-center gap-3 bg-background-full p-6 text-center"><p className="text-body-medium text-text-primary">{t("You don't have access to Search")}</p><p className="text-body-regular text-text-secondary">{t("Ask your workspace owner to give you access in Settings › Team.")}</p><a className="text-body-medium text-accent-600 hover:underline" href="/agent">{t("Go to Home")}</a></div>;
  const newChat = () => { setFresh(true); thread.clear(); setState({ open: [], expanded: false, profile: false }, "replace"); if (home) window.location.assign("/agent/search"); };
  const workOn = (state.open.includes("work") && (state.active ?? state.open.at(-1)) === "work");
  return (
    <AgentFrame
      agents={agents}
      agent={search}
      home={home}
      state={state}
      onState={setState}
      resolve={(id) => resolveArtifact(id)}
      profile={scene?.profile && scene.profile !== "1" ? <ProfileVariant variant={scene.profile} /> : <SearchProfile agent={search} />}
      onNew={newChat}
      links={[{ icon: RiListCheck3, label: workLabel, onClick: () => setState({ open: state.open.includes("work") ? state.open : [...state.open, "work"], active: "work", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push") }, ...DEFAULT_LINKS]}
      overlay={scene?.dialog ? <SceneDialog id={scene.dialog} /> : undefined}
      team={teamPill}
      header={<FrameHeader onNew={newChat} menu={[{ label: t("New chat"), onSelect: newChat }, { label: t("Past chats"), onSelect: () => setState({ open: state.open.includes("chats") ? state.open : [...state.open, "chats"], active: "chats", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push") }]} agent={search} needs={search.needs} onWork={() => setState(workOn ? { ...state, open: state.open.filter((x) => x !== "work"), active: undefined } : { open: state.open.includes("work") ? state.open : [...state.open, "work"], active: "work", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push")} workOn={workOn} />}
      center={scene ? <><SceneChat key={scene.id} scene={scene} /><AddMoneyHost preview={scene.money} /></> : <><SearchChat thread={thread} firstName={name.split(/\s+/)[0] ?? ""} empty={fresh} /><AddMoneyHost /></>}
    />
  );
}
