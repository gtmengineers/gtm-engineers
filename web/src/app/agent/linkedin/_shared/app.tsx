"use client";
import { t, tx } from "@/lib/i18n";
// One media agent's page in the shared frame (Phase A, demo data): agents list from the registry (with the five media
// agents' own rows), its chat, its artifacts (falling back to the shared frame's panels), its profile, Settings as the
// BoardUI modal, and every state from ?state=<scene>. Built like components/agent-frame/app.tsx, which it reuses.
import { RiFlowChart, RiListCheck3, RiSettings4Line } from "@remixicon/react";
import { useSearchParams, useRouter } from "next/navigation";
import { useEffect, useMemo, useState } from "react";
import { AgentFrame, FrameHeader, greetingLine, ProfileCard, useView, type AgentDef, type FrameArtifact, type FrameLink, helpLink } from "@/components/agent-ui/kit";
import { resolveFrameArtifact } from "@/components/agent-frame/app";
import { frameAgents, type AgentKey } from "@/components/agent-frame/registry";
import { liveCompany, useTeamPill } from "@/components/agent-frame/frame-api";
import { SettingsModal } from "@/components/agent-frame/settings";
import { useFrameUrl, useThemeParam } from "@/components/agent-frame/url";
import { MediaChat } from "./chat";
import { useOnOpenChat } from "@/components/agent-frame/past-chats";
import { useMediaHome, useMediaProfile } from "./home";
import { FlowsPanel, WorkPanel } from "./panels";
import { NeedsCard } from "./cards";
import { MEDIA_ROWS } from "./rows";
import type { MediaKey, MediaSpec, MMsg, MScene } from "./types";


/** The address that opens a scene. */
export function mediaHref(key: MediaKey, s: MScene): string {
  if (s.href) return s.href;
  const p = new URLSearchParams();
  if (s.open?.length) p.set("open", s.open.join(","));
  if (s.on) p.set("on", s.on);
  if (s.x) p.set("x", "1");
  if (s.profile) p.set("profile", "1");
  const qs = p.toString() ? `&${p.toString().replace(/%2C/g, ",").replace(/%3A/g, ":")}` : "";
  return `/agent/${key}?state=${s.id}${qs}`;
}

export function MediaApp({ spec }: { spec: MediaSpec }) {
  const router = useRouter();
  const sp = useSearchParams();
  useThemeParam();
  const scene = spec.scenes.find((s) => s.id === sp?.get("state"));
  const teamPill = useTeamPill(scene?.role === "editor" ? "marcus@fernway.io" : scene?.role === "viewer" ? "priya@fernway.io" : undefined);
  const [state, setState] = useFrameUrl();
  const [settings, setSettings] = useState<string | null>(sp?.get("settings") ?? null);
  const [chatKey, setChatKey] = useState(0);
  const [fresh, setFresh] = useState(false);
  // A typed ask or a card can open a Settings tab (e.g. Creatives' Products → Settings › Company › Products).
  useEffect(() => { const f = (e: Event) => setSettings((e as CustomEvent<string>).detail); window.addEventListener("media:settings", f); return () => window.removeEventListener("media:settings", f); }, []);
  const key = spec.key as AgentKey;
  const home = useMediaHome(spec);
  // The workspace (who's signed in, the company) and the sidebar's "Work · N" come from the frame's views.
  const session = useView("frame.session").data?.summary;
  const workLabel = useView("frame.work").data?.summary.label ?? t("Work");
  const profileSpec = useMediaProfile(spec.key);
  const agents: AgentDef[] = useMemo(() => {
    // Every row comes from the registry (which reads the media agents' Work and MEDIA_ROWS); this state can change its own row.
    const over: Partial<Record<AgentKey, Partial<AgentDef>>> = {};
    // A real company's row is its own status (frame.agents); the fixed rows are the demo's ("LinkedIn signed out").
    over[key] = liveCompany() ? { needs: home.needs } : { ...MEDIA_ROWS[spec.key], ...spec.row, needs: home.needs, ...(scene?.row ?? {}) };
    return frameAgents(over).filter((a) => scene?.role !== "editor" || ["chief", "linkedin", "outbound", "abm", spec.key].includes(a.id));
  }, [scene, spec, key, home.needs]);
  const me = agents.find((a) => a.id === key)!;

  const links: FrameLink[] = [
    { icon: RiListCheck3, label: workLabel, onClick: () => setState({ open: ["work"], active: "work", expanded: false, profile: false }, "push") },
    helpLink((h) => router.push(h)),
    { icon: RiSettings4Line, label: t("Settings"), onClick: () => setSettings("account") },
  ];
  const workOn = state.open.includes("work") && (state.active ?? state.open.at(-1)) === "work";
  const g = fresh ? "fresh" : scene ? (scene.greeting ?? "short") : "full";
  // Calm pass: one short sentence. A full opening adds at most 3 plain rows (title + one button); a fresh chat 3 quiet
  // suggestions. Teammate states greet the person signed in (Marcus edits, Priya views), like the frame.
  const who = scene?.role === "editor" ? "Marcus" : scene?.role === "viewer" ? "Priya" : session?.me.first ?? "";
  const n = home.needs;
  // Nothing waiting (a new company): the first jobs are the chips above the chat box, listed once, never a
  // second list of the same plays in the hello.
  const greeting: MMsg[] = spec.opening?.(scene) ?? (g === "none" ? []
    : g === "fresh" ? [{ from: key, say: (spec.fresh ? tx(spec.fresh) : t("What should we work on?")) }]
    : g === "full" ? [n ? { from: key, say: greetingLine(who, n), node: <NeedsCard spec={spec} /> } : { from: key, say: `${greetingLine(who)} ${(spec.fresh ? tx(spec.fresh) : t("What should we work on?"))}` }]
    // A state that opens with the agent speaking needs no extra hello (one sentence, calm pass).
    : scene?.msgs?.[0] && !("you" in scene.msgs[0]) && scene.msgs[0].say ? []
    : [{ from: key, say: greetingLine(who) }]);
  // Past chats with this agent, as the Chief and Search have; one opened leaves New chat.
  useOnOpenChat(key, () => setFresh(false));
  const newChat = () => { setFresh(true); setChatKey((k) => k + 1); setState({ open: [], expanded: false, profile: false }, "replace"); window.history.replaceState(null, "", window.location.pathname); };
  const resolve = (id: string): FrameArtifact | null => {
    const [kind, v] = id.split(":");
    if (kind === "work") return { id, label: t("Work"), icon: RiListCheck3, content: <WorkPanel spec={spec} variant={v} />, wide: true };
    if (kind === "flows") return { id, label: t("Flows"), icon: RiFlowChart, content: <FlowsPanel spec={spec} />, wide: state.expanded };
    return spec.resolve(id, state.expanded) ?? resolveFrameArtifact(id, state.expanded, key);
  };
  return (
    <AgentFrame
      agents={agents}
      agent={me}
      state={state}
      onState={setState}
      resolve={resolve}
      profile={profileSpec ? <ProfileCard agent={me} spec={profileSpec} /> : spec.profile}
      onNew={newChat}
      onAddAgent={() => setState({ open: ["add-agent"], active: "add-agent", expanded: false, profile: false }, "push")}
      links={links}
      team={teamPill}
      header={
        <FrameHeader
          agent={me} needs={scene?.row?.needs ?? home.needs} onNew={newChat} workOn={workOn}
          onWork={() => setState(workOn ? { ...state, open: state.open.filter((x) => x !== "work"), active: undefined } : { open: state.open.includes("work") ? state.open : [...state.open, "work"], active: "work", expanded: state.expanded, profile: false }, state.open.length ? "replace" : "push")}
          menu={[{ label: t("New chat"), onSelect: newChat }, ...(liveCompany() ? [{ label: t("Past chats"), onSelect: () => setState({ open: [...state.open.filter((x) => x !== "chats"), "chats"], active: "chats", expanded: false, profile: false }, "push") }] : [])]}
        />
      }
      onSettings={(tab) => setSettings(tab)}
      overlay={<SettingsModal key={settings ?? "closed"} open={!!settings} initial={settings ?? t("account")} onClose={() => setSettings(null)} />}
      center={
        <>
          {scene?.role && <div className="mx-auto w-full max-w-[860px] px-3 pt-1 lg:px-6"><p className="rounded-xl bg-background-tertiary-default px-3 py-2 text-center text-body-2-medium text-text-secondary">{scene.role === "viewer" ? t("Signed in as Priya (view only)") : t("Signed in as Marcus (sales rep · edit only · Jordan approves)")}</p></div>}
          <MediaChat key={`${scene?.id ?? "home"}-${chatKey}`} spec={spec} greeting={greeting} msgs={fresh ? [] : scene?.msgs ?? []} offline={scene?.offline} attachMenu={sp?.get("attach") === "menu"} empty={fresh} />
        </>
      }
    />
  );
}
