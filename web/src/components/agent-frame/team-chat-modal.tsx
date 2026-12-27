"use client";
import { t } from "@/lib/i18n";
// "Chat with your team": a people icon, "Choose who's
// joining the conversation.", chips with faces in a centred wrap (People, then Agents), an optional name, and a
// full-width Start chat that stays off until two are picked. The chat then sits in the sidebar list like an agent.
import { RiCloseLine, RiGroupLine } from "@remixicon/react";
import { useRouter } from "next/navigation";
import { useState } from "react";
import { Dialog } from "@/components/agent-ui/kit/a11y";
import { AgentAvatar, type AgentDef } from "@/components/agent-ui/kit";
import { Tag, TagGroup } from "@/components/agent-ui/base/tag-group/tag-group";
import { createChat, customDef, meId, useCustomAgents, usePeople } from "./frame-api";
import { frameAgents } from "./registry";

export function TeamChatModal({ onClose }: { onClose: () => void }) {
  const router = useRouter();
  const custom = useCustomAgents();
  const PEOPLE = usePeople();
  const agents: AgentDef[] = [...frameAgents({}, false).filter((a) => a.id !== "chief"), ...custom.map(customDef)];
  const [people, setPeople] = useState<Set<string>>(new Set());
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [name, setName] = useState("");
  if (typeof document === "undefined") return null;
  const count = people.size + picked.size;
  const auto = [...[...people].map((p) => PEOPLE.find((x) => x.id === p)!.first), ...agents.filter((a) => picked.has(a.id)).map((a) => a.short ?? a.name)].slice(0, 3).join(" + ");
  const start = async () => {
    const c = await createChat({ name: name.trim() || auto, people: [meId(), ...people], agents: [...picked] });
    onClose(); router.push(`/agent/chat/${c.id}`);
  };
  return (
    <Dialog label={t("New team chat")} onClose={onClose} overlayClassName="gtm-agent fixed inset-0 z-[100] flex items-center justify-center bg-black/50 sm:p-4" className="relative flex max-h-dvh w-full flex-col overflow-clip bg-background-full shadow-xs max-sm:h-dvh sm:max-h-[calc(100dvh-32px)] sm:w-[440px] sm:rounded-3xl">
        <div className="flex shrink-0 items-center justify-between px-4 pt-[max(1rem,env(safe-area-inset-top))] pb-2 sm:px-4 sm:pt-4">
          <h2 className="ps-1 text-[16px] leading-6 font-medium text-text-primary">{t("New team chat")}</h2>
          <button type="button" aria-label={t("Close")} onClick={onClose} className="flex size-8 cursor-pointer items-center justify-center rounded-full bg-background-tertiary-default text-foreground-icon-secondary hover:bg-background-tertiary-hover max-lg:size-11"><RiCloseLine className="size-4" aria-hidden /></button>
        </div>
        <div className="flex min-h-0 flex-1 flex-col items-center gap-5 overflow-y-auto px-4 pt-6 pb-4 text-center">
          <RiGroupLine className="size-9 text-foreground-icon-tertiary" aria-hidden />
          <p className="text-[14px] leading-5 text-text-secondary">{t("Choose who's joining the conversation.")}</p>
          <div className="flex flex-col items-center gap-2">
            <p className="text-[13px] leading-[18px] font-medium text-text-tertiary">{t("People")}</p>
            <TagGroup aria-label={t("People")} selectionMode="multiple" selectedKeys={people} onSelectionChange={(k) => setPeople(new Set([...(k as Set<string>)]))} className="items-center [&>div]:justify-center">
              {PEOPLE.filter((p) => p.id !== meId()).map((p) => <Tag key={p.id} id={p.id} textValue={p.first} className="h-[34px] gap-2 rounded-full ps-1.5 pe-3.5 max-lg:h-11"><span className="flex items-center gap-2"><span className="flex size-6 items-center justify-center rounded-full bg-background-tertiary-hover text-[11px] font-semibold text-text-secondary">{p.first[0]}</span>{p.first}</span></Tag>)}
            </TagGroup>
          </div>
          <div className="flex flex-col items-center gap-2">
            <p className="text-[13px] leading-[18px] font-medium text-text-tertiary">{t("Agents")}</p>
            <TagGroup aria-label={t("Agents")} selectionMode="multiple" selectedKeys={picked} onSelectionChange={(k) => setPicked(new Set([...(k as Set<string>)]))} className="items-center [&>div]:justify-center">
              {agents.map((a) => <Tag key={a.id} id={a.id} textValue={a.short ?? a.name} className="h-[34px] gap-2 rounded-full ps-1.5 pe-3.5 max-lg:h-11"><span className="flex items-center gap-2"><AgentAvatar tint={a.tint} agent={a.id} look={a.look} size="xs" badge={false} />{a.short ?? a.name}</span></Tag>)}
            </TagGroup>
          </div>
          <input aria-label={t("Chat name (optional)")} value={name} onChange={(e) => setName(e.target.value)} placeholder={auto || t("Name it (optional)")}
            className="h-10 w-full rounded-xl bg-background-primary-default px-3 text-center text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
        </div>
        <div className="shrink-0 px-4 pt-1 pb-[max(1rem,env(safe-area-inset-bottom))]">
          <button type="button" disabled={count < 2} onClick={() => { void start(); }} className="flex h-10 w-full cursor-pointer items-center justify-center rounded-full bg-linear-to-b from-accent-500 to-accent-600 text-body-medium text-white disabled:cursor-default disabled:from-background-tertiary-default disabled:to-background-tertiary-default disabled:text-text-tertiary max-lg:h-11">{t("Start chat")}</button>
        </div>
    </Dialog>
  );
}
