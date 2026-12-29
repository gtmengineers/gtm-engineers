"use client";
import { t } from "@/lib/i18n";
// What every agent page's frame adds from the workspace: team chats above the agents, and agents added
// from a skill. The agent layout wraps every page in this, so no page has to pass them.
import { usePathname } from "next/navigation";
import { useMemo, type ReactNode } from "react";
import { FrameExtrasContext, HintLayer, type AgentDef, type FrameExtras } from "@/components/agent-ui/kit";
import "./hints";
import "./patterns-seed";
import "./landing";
import { customById, customDef, useCustomAgents } from "./frame-api";
import { agentOf } from "./registry";
import { resolveFrameArtifact } from "./app";
import { gateArtifact } from "./live-gate";
import { SidebarPlaybooks } from "./sidebar-playbooks";
import { Toaster } from "@/components/agent-ui/base/toast/toast";
import { meId, personOf, useSession, useTeamChats } from "./frame-api";
import type { TMsg } from "@/contracts/frame";
import { useMentionAlerts } from "./chat-live";

/** An agent or added agent as a face/name, by id. */
export function defOf(id: string): AgentDef | undefined {
  const a = agentOf(id);
  if (a) return { id: a.key, name: a.name, short: a.short, tint: a.tint, href: a.href, preview: "" };
  const c = customById(id);
  return c ? customDef(c) : undefined;
}
export const nameOf = (id: string) => personOf(id)?.first ?? defOf(id)?.short ?? defOf(id)?.name ?? id;
const lastLine = (m?: TMsg) => (!m ? t("No messages yet") : m.deleted ? t("{value1}: message deleted", { value1: nameOf(m.from) }) : `${nameOf(m.from)}: ${m.text ?? m.event?.title ?? ""}`);

export function FrameExtrasProvider({ children }: { children: ReactNode }) {
  const chats = useTeamChats();
  // @mentions of me reach me on any page (a toast; the Mac app's notification).
  useMentionAlerts(useSession().me.id ?? "");
  const custom = useCustomAgents();
  const path = usePathname();
  const value: FrameExtras = useMemo(() => ({
    chats: chats.map((c) => ({
      id: c.id, name: c.name, href: `/agent/chat/${c.id}`, unread: c.unread, mentions: c.mentions, line: lastLine(c.msgs.at(-1)),
      faces: c.agents.map(defOf).filter((x): x is AgentDef => !!x), people: c.people.filter((p) => p !== meId()).map((p) => personOf(p)!.first),
    })),
    agents: custom.map(customDef),
    activeChat: path?.startsWith("/agent/chat/") ? path.split("/")[3] : undefined,
    resolve: (id: string) => resolveFrameArtifact(id, false, "chief"),
    gate: gateArtifact,
    below: <SidebarPlaybooks path={path ?? ""} />,
  }), [chats, custom, path]);
  return <FrameExtrasContext.Provider value={value}>{children}<Toaster position="top-end" /><HintLayer /></FrameExtrasContext.Provider>;
}
