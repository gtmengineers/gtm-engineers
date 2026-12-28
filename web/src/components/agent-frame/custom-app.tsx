"use client";
import { attachForAi, noPictures, withFiles } from "./attach";
import type { Attached } from "@/components/agent-ui/kit";
import { t, tx, msg } from "@/lib/i18n";
// An agent added from a skill: the same frame and chat as any agent. Its chat answers in demo mode with
// what it would do and which tools it may use; an update waiting shows as one card until you say yes or no.
// Live: a skill agent doesn't run work of its own yet, so it never answers as if it did. What you
// ask goes to the Chief of staff's chat, which answers on your own AI with the company's data and tools.
import { RiListCheck3, RiSettings4Line } from "@remixicon/react";
import { useMemo, useState } from "react";
import { useRouter } from "next/navigation";
import { useView } from "@/lib/data/hooks";
import { AgentFrame, AgentMsg, chatLog, ProfileCard, DayChip, EmptyChat, FrameHeader, PromptBar, UserMsg, useDraft, useFrame, type FrameLink, helpLink } from "@/components/agent-ui/kit";
import { resolveFrameArtifact } from "./app";
import { addCustomAgent, customById, customDef, removeCustomAgent, TOOL_WORDS, useProfile, useTeamPill, useWorkLabel } from "./frame-api";
import { frameAgents } from "./registry";
import { SettingsModal } from "./settings";
import { Primary } from "./ui";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { isLive } from "@/lib/data/api";
import { goInApp } from "./suggestions-panel";
import { useFrameUrl, useThemeParam } from "./url";

function Chat({ id }: { id: string }) {
  const a = customById(id)!;
  const me = customDef(a);
  const { openArtifact } = useFrame();
  const [input, setInput] = useDraft(id);
  const [msgs, setMsgs] = useState<{ you?: string; say?: string }[]>([]);
  const router = useRouter();
  const live = isLive("frame.session");
  const send = (att: Attached[] = []) => {
    const translationValue = input.trim(); if (!translationValue && !(live && att.length)) return; setInput("");
    const go = (words: string) => goInApp((h) => router.push(h), { agent: "chief", ask: a.skill?.slug ? t("For {agent}, follow our “{skill}” skill: {ask}", { agent: a.name, skill: a.skill.slug, ask: words }) : t("For {agent} ({does}): {ask}", { agent: a.name, does: a.does[0] ?? a.name, ask: words }) });
    // Files go to the app first; the question names them for the Chief to read (agent-frame/attach.ts).
    if (live && att.length) { void attachForAi(att).then((lines) => go(withFiles(translationValue, lines))).catch((e: Error) => setMsgs((p) => [...p, { you: translationValue || att.map((x) => x.name).join(", ") }, { say: e.message }])); return; }
    if (live) { go(translationValue); return; }
    setMsgs((p) => [...p, { you: translationValue }, { say: t("I'll do that with {value1}. Anything I'd write or send waits for your yes.", { value1: a.tools.map((x) => tx(TOOL_WORDS[x].label).toLowerCase()).join(", ") || t("no tools") }) }]);
  };
  return (
    <>
      <div className="relative min-h-0 flex-1 overflow-y-auto">
        {msgs.length === 0 && !a.update ? (
          <div className="flex min-h-full w-full flex-col"><EmptyChat agent={me} title={t("{value1}. What should we work on?", { value1: a.name })} line={live ? t("Your Chief of staff answers for {agent} for now, on your own AI.", { agent: a.name }) : `${a.does[0]}.`} /></div>
        ) : (
          <div {...chatLog()} className="mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            <DayChip />
            {a.update && (
              <AgentMsg agent={me} text={t("Version {value1} of my skill is out. I keep using {value2} until you say yes.", { value1: a.update.version, value2: a.skill?.version })}>
                <div><Primary compact label={t("See what changed")} onClick={() => openArtifact(`add-agent:update:${a.id}`)} /></div>
              </AgentMsg>
            )}
            {msgs.map((m, i) => (m.you ? <UserMsg key={i} text={m.you} /> : <AgentMsg key={i} agent={me} text={m.say} />))}
          </div>
        )}
      </div>
      <PromptBar value={input} onChange={setInput} onSend={send} noPicture={noPictures(live)} placeholder={live ? t("Ask the Chief of staff for {value1}", { value1: a.name }) : t("Ask {value1}", { value1: a.name })} />
    </>
  );
}

export function CustomAgentApp({ id }: { id: string }) {
  useThemeParam();
  const agentsView = useView("frame.customAgents");
  const a = (agentsView.data?.rows ?? []).find((x) => x.id === id);
  const [state, setState] = useFrameUrl();
  const [settings, setSettings] = useState<string | null>(null);
  const agents = useMemo(() => frameAgents(), []);
  const teamPill = useTeamPill();
  const profile = useProfile(id);
  const workText = useWorkLabel();
  const router = useRouter();
  if (!a && agentsView.loading) return null;
  if (!a) return <div className="flex h-dvh items-center justify-center bg-background-full text-body-regular text-text-secondary">{t("No agent called that.")}</div>;
  const me = customDef(a);
  const links: FrameLink[] = [
    { icon: RiListCheck3, label: workText, onClick: () => setState({ open: ["work"], active: "work", expanded: false, profile: false }, "push") },
    helpLink((h) => router.push(h)),
    { icon: RiSettings4Line, label: msg("Settings"), onClick: () => setSettings("account") },
  ];
  return (
    <AgentFrame agents={agents} agent={me} state={state} onState={setState} onSettings={setSettings} links={links} profile={profile && !isLive("frame.session") ? <ProfileCard agent={me} spec={profile} /> : null}
      resolve={(x) => resolveFrameArtifact(x, state.expanded, "chief")}
      team={teamPill}
      header={<FrameHeader agent={me} menu={[...(a.update ? [{ label: t("Update to {value1}", { value1: a.update.version }), onSelect: () => setState({ open: [`add-agent:update:${a.id}`], expanded: false, profile: false }, "push") }] : []),
        // Remove: gone from the team at once; Undo adds it back as it was.
        { label: msg("Remove this agent"), onSelect: () => { const { id: _id, added: _added, ...keep } = a; void removeCustomAgent(a.id).then(() => { toast(t("Removed {value1}", { value1: a.name }), { actions: [{ label: msg("Undo"), onClick: () => void addCustomAgent(keep) }] }); router.push("/agent"); }); } }]} />}
      overlay={<SettingsModal key={settings ?? "closed"} open={!!settings} initial={settings ?? "account"} onClose={() => setSettings(null)} />}
      center={<Chat key={a.id} id={a.id} />}
    />
  );
}
