"use client";
import { useOpenWork } from "@/components/agent-ui/kit/work-link";
import { fmtList, t, tn, tx, msg } from "@/lib/i18n";
// A team chat: one thread for everyone, a pinned goal,
// @person notifies them (a badge here, an email note), @agent asks that agent and it answers in the chat, agents post
// key events (approval needed, hand-off, win) as cards that open the right place, replies sit in a thread on the right,
// and Members (right panel) adds or removes people and agents.
// Address: /agent/chat/<id> · ?open=members · ?open=thread:<msg> · ?state=empty | mention | asked.
import { RiArrowRightUpLine, RiCheckLine, RiGroupLine, RiListCheck3, RiMore2Line, RiPushpinLine, RiSettings4Line, RiShareForwardLine, RiTrophyLine, RiUserAddLine } from "@remixicon/react";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { AgentAvatar, AgentFrame, chatLog, allNotices, AgentMsg, DayChip, EmptyChat, PromptBar, UserMsg, useDraft, useFrame, type AgentDef, type FrameArtifact, type FrameLink } from "@/components/agent-ui/kit";

import { resolveFrameArtifact } from "./app";
import { customAgents, customDef } from "./frame-api";
import { defOf, nameOf } from "./extras";
import { frameAgents } from "./registry";
import { SettingsModal } from "./settings";
import { approveInChat, markRead, meFirst, meId, mentionsIn, people as allPeople, personOf, postInChat, updateChat, useSession, useTeamChats, useTeamPill, useWorkLabel } from "./frame-api";
import type { ChatEvent, TeamChat, TMsg } from "@/contracts/frame";
import { Primary } from "./ui";
import { useChatPresence } from "./chat-live";
import { runAction, useView } from "@/lib/data/hooks";
import { TokenInput } from "@/components/agent-ui/base/token-input/token-input";
import type { TokenInputValue } from "@/components/agent-ui/base/token-input/token-input-model";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { NotificationCenter, type NotificationCenterItem } from "@/components/agent-ui/application/notification-center/notification-center";
import { RiNotification3Line } from "@remixicon/react";
import { useFrameUrl, useThemeParam } from "./url";

const now = () => t("Now");
let seq = 0;
const nid = () => `t${Date.now().toString(36)}${seq++}`;

/** Everyone you can @ in this chat: people by first name, agents by name and short name. */
function mentionables(c: TeamChat) {
  return [
    ...c.people.map((p) => ({ id: p, names: [personOf(p)!.first], label: personOf(p)!.first, sub: personOf(p)!.role })),
    ...c.agents.map((a) => { const d = defOf(a); return { id: a, names: [d?.name ?? a, ...(d?.short ? [d.short] : [])], label: d?.short ?? d?.name ?? a, sub: t("Agent") }; }),
  ];
}

/** "@Jordan" and "@ABM" in a message, set a little heavier so you see who was called in. */
function Rich({ text, names }: { text: string; names: string[] }) {
  if (!names.length) return <>{text}</>;
  const re = new RegExp(`(@(?:${names.map((n) => n.replace(/[.*+?^${}()|[\]\\&]/g, "\\$&")).sort((a, b) => b.length - a.length).join("|")}))`, "gi");
  return <>{text.split(re).map((p, i) => (i % 2 ? <span key={i} className="font-semibold">{p}</span> : p))}</>;
}

function Initials({ id, size = 20 }: { id: string; size?: number }) {
  return <span aria-hidden className="flex shrink-0 items-center justify-center rounded-full bg-background-tertiary-hover font-semibold text-text-secondary" style={{ width: size, height: size, fontSize: size * 0.5 }}>{personOf(id)?.first[0]}</span>;
}

function EventCard({ ev, chatId, msgId }: { ev: ChatEvent; chatId: string; msgId: string }) {
  const router = useRouter();
  const Icon = ev.k === "approve" ? RiCheckLine : ev.k === "handoff" ? RiShareForwardLine : RiTrophyLine;
  const label = ev.k === "approve" ? t("Needs your yes") : ev.k === "handoff" ? t("Hand-off") : t("Win");
  // The server runs the card's action as you (your role decides) and writes who approved it.
  const again = () => { void runAction("chief.prepareAgain", { callId: String(ev.k === "approve" ? ev.action?.body?.callId ?? "" : "") }).catch((e: Error) => toast(t("Can't prepare it again"), { description: e.message, status: "error" })); };
  const approve = () => { void approveInChat(chatId, msgId, "").catch((e: Error) => toast(t("Not approved"), { description: e.message, status: "error" })); };
  return (
    <div data-event={ev.k} className="flex w-full max-w-[520px] flex-col gap-3 rounded-[20px] bg-background-primary-default p-3 ring-1 ring-inset ring-border-button-default">
      <span className="flex items-center gap-2 text-[13px] leading-[18px] font-medium text-text-tertiary"><Icon className="size-4" aria-hidden />{tx(label)}</span>
      <span className="flex flex-col gap-0.5">
        <span className="text-[14px] leading-5 font-medium text-text-primary">{tx(ev.title)}</span>
        <span className="text-[14px] leading-5 text-text-secondary">{tx(ev.line ?? "")}</span>
      </span>
      <div className="flex flex-wrap items-center gap-2">
        {ev.k === "approve" && (ev.done === "expired" && ev.action?.body?.callId ? <span className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary">{t("Nobody answered in 30 days")}<Primary compact variant="secondary" label={t("Prepare again")} onClick={again} /></span> : ev.done ? <span className="flex items-center gap-1.5 text-body-2-regular text-text-secondary"><RiCheckLine className="size-4" aria-hidden />{tx(ev.done)}</span> : <Primary compact label={t("Approve")} price={ev.price} onClick={approve} />)}
        <Primary compact variant="secondary" label={ev.k === "approve" ? t("Open it") : ev.k === "handoff" ? t("Open the brief") : t("See the account")} onClick={() => router.push(ev.open)} />
      </div>
    </div>
  );
}

function Message({ m, c, names, onThread }: { m: TMsg; c: TeamChat; names: string[]; onThread?: () => void }) {
  const p = personOf(m.from);
  const replies = m.replies?.length ? (
    <button type="button" onClick={onThread} className="flex w-fit cursor-pointer items-center gap-1.5 rounded-lg px-1 text-[13px] leading-[18px] font-medium text-text-secondary hover:text-text-primary">
      <span className="flex -space-x-1">{[...new Set(m.replies.map((r) => r.from))].slice(0, 3).map((f) => personOf(f) ? <Initials key={f} id={f} size={18} /> : <AgentAvatar key={f} tint="sand" agent={f} look={defOf(f)?.look} size="xs" badge={false} />)}</span>
      {tn(m.replies.length, "{count} reply", "{count} replies")}<span className="font-normal text-text-tertiary">{t("· last {value1}", { value1: m.replies.at(-1)!.at })}</span>
    </button>
  ) : null;
  if (m.deleted) return <p className={`text-[13px] leading-[18px] text-text-tertiary ${m.from === meId() ? "self-end" : ""}`}>{t("Message deleted")}</p>;
  if (m.from === meId()) return <OwnMessage m={m} c={c} replies={replies} />;
  if (p) return (
    <div className="group/msg flex w-full min-w-0 flex-col gap-2">
      <p className="w-fit max-w-[520px] rounded-[20px] bg-background-tertiary-default p-3 text-[14px] leading-5 break-words text-text-primary"><Rich text={m.text ?? ""} names={names} />{m.edited && <span className="ms-1.5 text-[13px] text-text-tertiary">{t("(edited)")}</span>}</p>
      <div className="flex items-center gap-1.5 ps-1"><Initials id={m.from} /><span className="text-[13px] leading-[18px] font-medium text-text-secondary">{p.first}</span><span className="text-[13px] leading-[18px] text-text-tertiary">{m.at}</span>
        {onThread && !m.replies?.length && <button type="button" onClick={onThread} className="ms-2 cursor-pointer text-[13px] leading-[18px] text-text-tertiary opacity-0 group-hover/msg:opacity-100 hover:text-text-primary focus-visible:opacity-100 [@media(hover:none)]:opacity-100">{t("Reply in thread")}</button>}
      </div>
      {replies}
    </div>
  );
  const d = defOf(m.from) ?? { id: m.from, name: m.from, tint: "sand" as const, href: "#", preview: "" };
  return (
    <div className="flex flex-col gap-1.5">
      <AgentMsg agent={d} named face={m.thinking ? "thinking" : "idle"} thinking={m.thinking ? t("{value1} is thinking", { value1: d.short ?? d.name }) : undefined} text={m.thinking ? undefined : m.text} actions={!m.thinking && !!m.text}>
        {m.event && <EventCard ev={m.event} chatId={c.id} msgId={m.id} />}
      </AgentMsg>
      {replies}
    </div>
  );
}

/** Your own message: Edit (in place) and Delete, on hover or focus. */
function OwnMessage({ m, c, replies }: { m: TMsg; c: TeamChat; replies: ReactNode }) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(m.text ?? "");
  const save = () => { const translationValue = text.trim(); if (!translationValue || translationValue === m.text) { setEditing(false); return; } void runAction("frame.editChatMessage", { chatId: c.id, msgId: m.id, text: translationValue }).then(() => setEditing(false), (e: Error) => toast(t("Not saved"), { description: e.message, status: "error" })); };
  const del = () => { void runAction("frame.deleteChatMessage", { chatId: c.id, msgId: m.id }).catch((e: Error) => toast(t("Not deleted"), { description: e.message, status: "error" })); };
  const link = "cursor-pointer text-[13px] leading-[18px] text-text-tertiary hover:text-text-primary";
  return (
    <div className="group/own flex flex-col items-end gap-1.5">
      {editing ? (
        <div className="flex w-full max-w-[520px] flex-col items-end gap-2">
          <textarea aria-label={t("Edit your message")} value={text} onChange={(e) => setText(e.target.value)} rows={Math.min(6, Math.max(2, text.split("\n").length))} className="w-full rounded-[20px] bg-background-tertiary-default p-3 text-[14px] leading-5 text-text-primary outline-none ring-1 ring-inset ring-border-button-default" />
          <div className="flex gap-2"><Primary compact variant="secondary" label={t("Cancel")} onClick={() => { setText(m.text ?? ""); setEditing(false); }} /><Primary compact label={t("Save message")} onClick={save} /></div>
        </div>
      ) : <UserMsg text={m.text ?? ""} />}
      {!editing && (
        <div className="flex items-center gap-3 opacity-0 group-hover/own:opacity-100 focus-within:opacity-100 [@media(hover:none)]:opacity-100">
          {m.edited && <span className="text-[13px] leading-[18px] text-text-tertiary">{t("Edited")}</span>}
          <button type="button" className={link} onClick={() => setEditing(true)}>{t("Edit")}</button>
          <button type="button" className={link} onClick={del}>{t("Delete")}</button>
        </div>
      )}
      {replies}
    </div>
  );
}

/** Older messages, 50 at a time, above the newest 50 that come with the chat. */
function Earlier({ c, names, pages, setPages }: { c: TeamChat; names: string[]; pages: string[]; setPages: (p: string[]) => void }) {
  const { openArtifact } = useFrame();
  return (
    <>
      {pages.map((before) => <EarlierPage key={before} c={c} before={before} names={names} onOpen={(id) => openArtifact(`thread:${id}`)} onMore={(next) => { if (!pages.includes(next)) setPages([next, ...pages]); }} isFirst={before === pages[0]} />)}
      {!pages.length && c.older && <button type="button" onClick={() => setPages([c.older!])} className="mx-auto cursor-pointer rounded-full px-3 py-1 text-[13px] leading-[18px] font-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:text-text-primary">{t("Show earlier messages")}</button>}
    </>
  );
}
function EarlierPage({ c, before, names, onOpen, onMore, isFirst }: { c: TeamChat; before: string; names: string[]; onOpen: (id: string) => void; onMore: (next: string) => void; isFirst: boolean }) {
  const page = useView("frame.chatHistory", { chatId: c.id, before }).data;
  if (!page) return <p className="mx-auto text-[13px] text-text-tertiary">{t("Loading earlier messages…")}</p>;
  const msgs = [...page.rows].reverse();
  return (
    <>
      {isFirst && page.nextCursor && <button type="button" onClick={() => onMore(page.nextCursor!)} className="mx-auto cursor-pointer rounded-full px-3 py-1 text-[13px] leading-[18px] font-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:text-text-primary">{t("Show earlier messages")}</button>}
      {msgs.map((m) => <Message key={m.id} m={m} c={c} names={names} onThread={() => onOpen(m.id)} />)}
    </>
  );
}

/** One way to post: from the chat or a thread. @people get notified; @agents answer in the same place. The post (the
 *  message, a Thinking line for each @agent, and each agent's answer queued) is one request the server keeps whole
 *. Its ids are made once per text, so sending the same words again after a failure or a lost
 *  answer posts them once. Resolves when the server has it; rejects with why not. */
function usePost(c: TeamChat, thread?: string, here?: Map<string, string>) {
  const ids = useRef<{ text: string; msg: string; asks: Map<string, string> } | null>(null);
  return (text: string): Promise<void> => {
    const translationValue = text.trim(); if (!translationValue) return Promise.resolve();
    const who = mentionsIn(translationValue, mentionables(c));
    if (ids.current?.text !== translationValue) ids.current = { text: translationValue, msg: nid(), asks: new Map() };
    const made = ids.current;
    const msg: TMsg = { id: made.msg, from: meId(), at: now(), text: translationValue };
    const people = who.filter((w) => personOf(w) && w !== meId());
    const agents = who.filter((w) => !personOf(w));
    const asks: TMsg[] = agents.map((a) => { if (!made.asks.has(a)) made.asks.set(a, nid()); return { id: made.asks.get(a)!, from: a, at: now(), thinking: true }; });
    return postInChat(c.id, [msg, ...asks], thread).then(() => {
      ids.current = null;
      // @people: BoardUI's toast says who was told; they get a badge and an email.
      const away = people.filter((p) => !here?.has(p));
      if (people.length) toast(tn(people.length, "{people} gets a notification", "{people} get a notification", { people: fmtList(people.map((p) => personOf(p)!.first)) }), { description: away.length ? t("And an email if they've been away a while.") : t("They're in the chat now."), status: "information" });
    });
  };
}

/** The composer with an @ list: type @ and pick a person or an agent. */
function Composer({ c, thread, placeholder }: { c: TeamChat; thread?: string; placeholder: string }) {
  const [input, setInputRaw] = useDraft(`team:${c.id}${thread ? `:${thread}` : ""}`);
  // Who's here and typing (live, nothing stored); the composer says you're typing every few seconds.
  const presence = useChatPresence(thread ? "" : c.id, meId());
  const setInput = (t: string) => { setInputRaw(t); presence.typed(t); };
  const post = usePost(c, thread, presence.here);
  // A post on its way keeps its words in the box (kept across a reload too) until the server has it; one that
  // didn't go stays there with why and Send again (the box was cleared before it went).
  const typed = useRef(input); typed.current = input; // words typed while it goes stay
  const [sending, setSending] = useState(false);
  const [failed, setFailed] = useState("");
  const send = () => {
    const words = input; if (!words.trim() || sending) return;
    setSending(true); setFailed("");
    post(words).then(() => { if (typed.current === words) setInputRaw(""); presence.sent(); }, (e: Error) => setFailed(e?.message || t("Not sent"))).finally(() => setSending(false));
  };
  const at = /(^|\s)@([\w& ]{0,20})$/.exec(input);
  const opts = at ? mentionables(c).filter((o) => o.id !== meId() && o.label.toLowerCase().startsWith(at[2]!.toLowerCase())).slice(0, 6) : [];
  return (
    <div className="relative shrink-0">
      {opts.length > 0 && (
        <div role="listbox" aria-label={t("Mention")} className="absolute start-3 bottom-full z-10 mb-2 flex w-64 flex-col rounded-2xl bg-background-primary-default p-1.5 shadow-lg ring-1 ring-border-button-default">
          {opts.map((o) => (
            <button key={o.id} type="button" role="option" aria-selected={false} onClick={() => setInput(input.replace(/@([\w& ]{0,20})$/, `@${o.label} `))} className="flex min-h-10 cursor-pointer items-center gap-2 rounded-xl px-2 text-start hover:bg-background-secondary-hover">
              {personOf(o.id) ? <Initials id={o.id} size={22} /> : <AgentAvatar tint="sand" agent={o.id} look={defOf(o.id)?.look} size="xs" badge={false} />}
              <span className="text-[14px] leading-5 font-medium text-text-primary">{tx(o.label)}</span><span className="ms-auto text-[13px] text-text-tertiary">{tx(o.sub ?? "")}</span>
            </button>
          ))}
        </div>
      )}
      {!thread && (presence.typing.length > 0 || presence.here.size > 0) && (
        <p aria-live="polite" data-presence className="px-4 pb-1 text-[13px] leading-[18px] text-text-tertiary">
          {presence.typing.length ? tn(presence.typing.length, "{people} is typing…", "{people} are typing…", { people: fmtList(presence.typing) }) : t("Here now: {value1}", { value1: [...presence.here.values()].join(", ") })}
        </p>
      )}
      {failed && <p role="alert" className="flex items-center gap-2 px-4 pb-1 text-[13px] leading-[18px] text-text-secondary">{t("Not sent: {why}", { why: tx(failed) })}<button type="button" onClick={send} className="cursor-pointer font-medium text-text-primary underline">{t("Send again")}</button></p>}
      <PromptBar value={input} onChange={setInput} placeholder={placeholder} working={sending || (thread ? c.msgs.find((m) => m.id === thread)?.replies ?? [] : c.msgs).some((m) => m.thinking)} onSend={send} />
    </div>
  );
}

function Thread({ c, msgs, names }: { c: TeamChat; msgs: TMsg[]; names: string[] }) {
  const { openArtifact } = useFrame();
  return <>{msgs.map((m) => <Message key={m.id} m={m} c={c} names={names} onThread={() => openArtifact(`thread:${m.id}`)} />)}</>;
}

function ThreadPanel({ c, id }: { c: TeamChat; id: string }) {
  // The message from the newest ones that come with the chat, else from the server wherever it is in the chat (a thread on an older message said it wasn't here), read again when the chat changes.
  const inWindow = c.msgs.find((x) => x.id === id);
  const one = useView("frame.chatHistory", { chatId: c.id, msgId: id });
  const refetch = useRef(one.refetch); refetch.current = one.refetch;
  useEffect(() => { if (!inWindow) refetch.current(); }, [c, inWindow]);
  const m = inWindow ?? one.data?.rows?.[0];
  const names = mentionables(c).flatMap((x) => x.names);
  if (!m) return <p className="p-4 text-body-regular text-text-secondary">{one.data || one.error ? t("That message isn't here any more.") : t("Loading the thread…")}</p>;
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div {...chatLog(t("Thread"))} className="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-3 pt-2 pb-4">
        <Message m={{ ...m, replies: undefined }} c={c} names={names} />
        <p className="flex items-center gap-2 text-[13px] leading-[18px] text-text-tertiary"><span className="h-px flex-1 bg-separator-border" />{tn(m.replies?.length ?? 0, "{count} reply", "{count} replies")}<span className="h-px flex-1 bg-separator-border" /></p>
        {(m.replies ?? []).map((r) => <Message key={r.id} m={r} c={c} names={names} />)}
      </div>
      <Composer c={c} thread={id} placeholder={t("Reply in thread")} />
    </div>
  );
}

function MembersPanel({ c }: { c: TeamChat }) {
  const [invite, setInvite] = useState<TokenInputValue>([]);
  const all = [...frameAgents({}, false), ...customAgents().map(customDef)];
  const Row = ({ face, name, sub, action }: { face: ReactNode; name: string; sub: string; action?: ReactNode }) => (
    <div className="flex min-h-14 items-center gap-3 border-b border-separator-border py-2 last:border-b-0">{face}<span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-[14px] leading-5 font-medium text-text-primary">{name}</span><span className="truncate text-[14px] leading-5 text-text-tertiary">{sub}</span></span>{action}</div>
  );
  const btn = (label: string, on: () => void) => <button type="button" onClick={on} className="h-8 shrink-0 cursor-pointer rounded-full px-3 text-body-2-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover max-lg:h-11">{tx(label)}</button>;
  const set = (f: (x: TeamChat) => TeamChat) => { const n = f(c); void updateChat(c.id, { name: n.name, goal: n.goal, people: n.people, agents: n.agents }); };
  const outPeople = allPeople().filter((p) => !c.people.includes(p.id));
  const outAgents = all.filter((a) => !c.agents.includes(a.id));
  return (
    <div className="flex flex-col gap-5 px-3 pt-2 pb-6">
      {c.goal && <p className="flex items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2.5 text-[14px] leading-5 text-text-secondary"><RiPushpinLine className="size-4 shrink-0" aria-hidden />{c.goal.title}{c.goal.due ? ` · ${c.goal.due}` : ""}</p>}
      <section className="flex flex-col gap-1">
        <h4 className="px-1 text-[13px] leading-[18px] font-medium text-text-tertiary">{t("People · {value1}", { value1: c.people.length })}</h4>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3 py-1">
          {c.people.map((p) => <Row key={p} face={<Initials id={p} size={32} />} name={p === meId() ? t("{name} (you)", { name: personOf(p)!.name }) : personOf(p)!.name} sub={tx(personOf(p)!.role)} action={p === meId() ? undefined : btn(t("Remove"), () => set((x) => ({ ...x, people: x.people.filter((y) => y !== p) })))} />)}
        </div>
      </section>
      <section className="flex flex-col gap-1">
        <h4 className="px-1 text-[13px] leading-[18px] font-medium text-text-tertiary">{t("Agents · {value1}", { value1: c.agents.length })}</h4>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3 py-1">
          {c.agents.map((a) => { const d = defOf(a); return d ? <Row key={a} face={<AgentAvatar tint={d.tint} agent={d.id} look={d.look} size="sm" badge={false} />} name={d.name} sub={t("Answers when @mentioned · posts key events")} action={btn(t("Remove"), () => set((x) => ({ ...x, agents: x.agents.filter((y) => y !== a) })))} /> : null; })}
        </div>
      </section>
      <section className="flex flex-col gap-1.5">
        <h4 className="px-1 text-[13px] leading-[18px] font-medium text-text-tertiary">{t("Invite")}</h4>
        <div className="rounded-2xl bg-background-secondary-default p-2">
          <TokenInput aria-label={t("Invite people or agents")} placeholder={t("Type @ to pick people or agents, then Enter")} multiline={false} value={invite} onValueChange={setInvite}
            triggers={[{ char: "@", type: "member", title: msg("People and agents"), items: [...outPeople.map((p) => ({ id: p.id, label: p.first, description: p.role })), ...outAgents.map((a) => ({ id: a.id, label: a.short ?? a.name, description: t("Agent") }))] }]}
            onSubmit={(v) => { const ids = v.filter((x): x is Exclude<typeof x, string> => typeof x !== "string").map((t) => t.value); if (!ids.length) return; set((x) => ({ ...x, people: [...x.people, ...ids.filter((i) => allPeople().some((p) => p.id === i)) as TeamChat["people"]], agents: [...x.agents, ...ids.filter((i) => !allPeople().some((p) => p.id === i))] })); setInvite([]); }} />
        </div>
      </section>
      {(outPeople.length > 0 || outAgents.length > 0) && (
        <section className="flex flex-col gap-1">
          <h4 className="flex items-center gap-1.5 px-1 text-[13px] leading-[18px] font-medium text-text-tertiary"><RiUserAddLine className="size-4" aria-hidden />{t("Add")}</h4>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3 py-1">
            {outPeople.map((p) => <Row key={p.id} face={<Initials id={p.id} size={32} />} name={p.name} sub={tx(p.role)} action={btn(t("Add"), () => set((x) => ({ ...x, people: [...x.people, p.id] })))} />)}
            {outAgents.map((a) => <Row key={a.id} face={<AgentAvatar tint={a.tint} agent={a.id} look={a.look} size="sm" badge={false} />} name={a.name} sub={t("Agent")} action={btn(t("Add"), () => set((x) => ({ ...x, agents: [...x.agents, a.id] })))} />)}
          </div>
        </section>
      )}
    </div>
  );
}

/** Mentions and key events across team chats: BoardUI's Notification Center. */
function Mentions({ onOpen }: { onOpen: (href: string) => void }) {
  const chats = useTeamChats();
  const items: NotificationCenterItem[] = chats.flatMap((c) => c.msgs.flatMap((m): NotificationCenterItem[] => {
    const out: NotificationCenterItem[] = [];
    if (m.text?.includes(`@${meFirst()}`)) out.push({ id: `${c.id}|${m.id}`, category: "mentions", group: c.name, title: t("{value1} mentioned you", { value1: nameOf(m.from) }), description: m.text, timestamp: m.at, unread: !!c.mentions, avatar: personOf(m.from) ? { initials: personOf(m.from)!.first[0] } : undefined, actions: [{ id: "open", label: msg("Open") }] });
    if (m.event?.k === "approve" && !m.event.done) out.push({ id: `${c.id}|${m.id}`, category: "activity", group: c.name, title: m.event.title, description: m.event.line, timestamp: m.at, unread: true, status: "information", actions: [{ id: "open", label: msg("Open") }] });
    return out;
  }));
  // Alerts that fired ("Tell me when…", pattern 8) arrive here too.
  for (const n of allNotices()) items.unshift({ id: n.id, category: n.category, group: n.group, title: n.title, description: n.description, timestamp: n.timestamp, unread: n.unread });
  return <div className="px-2 pb-4"><NotificationCenter notifications={items} defaultTab="mentions" title={t("Notifications")} emptyMessage={t("Nothing new.")} onAction={(nid) => onOpen(`/agent/chat/${nid.split("|")[0]}`)} /></div>;
}

export function TeamChatApp({ id }: { id: string }) {
  useThemeParam();
  const sp = useSearchParams();
  const router = useRouter();
  const scene = sp?.get("state");
  const chats = useTeamChats();
  const live = chats.find((c) => c.id === id);
  const openWork = useOpenWork();
  const [state, setState] = useFrameUrl();
  const [settings, setSettings] = useState<string | null>(null);
  const [earlier, setEarlier] = useState<string[]>([]);
  const scroller = useRef<HTMLDivElement>(null);
  // Follow the newest message while you're at the bottom (replies grow in place: "thinking" → the answer); once you
  // scroll up, stay where you are until you come back down.
  const pinned = useRef(true);
  const content = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = scroller.current, inner = content.current; if (!el || !inner) return;
    const onScroll = () => { pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80; };
    const follow = () => { if (pinned.current) el.scrollTop = el.scrollHeight; };
    follow();
    el.addEventListener("scroll", onScroll, { passive: true });
    const ro = new ResizeObserver(follow); ro.observe(inner);
    return () => { el.removeEventListener("scroll", onScroll); ro.disconnect(); };
  });
  // Open and reading: new messages are read as they arrive (the unread badge stays honest).
  const count = live?.msgs.length ?? 0;
  useEffect(() => { markRead(id).catch(() => {}); }, [id, count]);   // cut off by a reload: read again when it opens
  // ?state=asked: Sarah asks ABM here and it answers (demo of "@agent asks that agent").
  const asked = useRef(false);
  useEffect(() => {
    if (scene !== "asked" || asked.current || !live) return; asked.current = true;
    void postInChat(id, [{ id: "ask1", from: meId(), at: now(), text: "@ABM how are the 40 accounts doing this week?" }, { id: "ask2", from: "abm", at: now(), thinking: true }]);
  }, [scene, id, live]);
  const agents = useMemo(() => frameAgents(), []);
  const { me: ME } = useSession();
  const teamPill = useTeamPill();
  const workText = useWorkLabel();
  const c: TeamChat | undefined = live && scene === "empty" ? { ...live, msgs: [] } : live;
  if (!c) return <div className="flex h-dvh items-center justify-center bg-background-full text-body-regular text-text-secondary">{t("No chat called that.")} <a className="ms-1 underline" href="/agent">{t("Back to your agents")}</a></div>;
  const names = mentionables(c).flatMap((x) => x.names);
  const faces = c.agents.map(defOf).filter((x): x is AgentDef => !!x);
  const links: FrameLink[] = [
    { icon: RiListCheck3, label: workText, id: "work", onClick: openWork },
    { icon: RiSettings4Line, label: msg("Settings"), onClick: () => setSettings("account") },
  ];
  const resolve = (x: string): FrameArtifact | null => {
    if (x === "members") return { id: x, label: t("Members"), icon: RiGroupLine, content: <MembersPanel c={c} /> };
    if (x === "notifications") return { id: x, label: t("Notifications"), icon: RiNotification3Line, content: <Mentions onOpen={(href) => router.push(href)} /> };
    if (x.startsWith("thread:")) return { id: x, label: t("Thread"), icon: RiArrowRightUpLine, content: <ThreadPanel c={c} id={x.slice(7)} /> };
    return resolveFrameArtifact(x, state.expanded, "chief");
  };
  const mentionNote = scene === "mention" ? c.msgs.find((m) => m.text?.includes(`@${meFirst()}`)) : undefined;
  return (
    <AgentFrame
      agents={agents}
      state={state}
      onState={setState}
      resolve={resolve}
      onSettings={setSettings}
      links={links}
      team={teamPill}
      header={
        <header className="flex h-14 shrink-0 items-center gap-1.5 px-2 lg:px-3">
          <span className="gtm-glass">
            <span aria-hidden className="gtm-glass-blur" /><span aria-hidden className="gtm-glass-tint" /><span aria-hidden className="gtm-glass-sheen" /><span aria-hidden className="gtm-glass-stroke" />
            <button type="button" onClick={() => setState({ open: ["members"], active: "members", expanded: false, profile: false }, "push")} title={t("Members")}
              className="relative z-10 flex h-[31px] min-w-0 max-w-full cursor-pointer items-center gap-2 rounded-full ps-1.5 pe-3 text-[13px] leading-[18px] font-medium text-text-secondary max-lg:min-h-11">
              <span className="flex -space-x-1.5">{faces.slice(0, 3).map((f) => <AgentAvatar key={f.id} tint={f.tint} agent={f.id} look={f.look} size="xs" badge={false} />)}</span>
              <span className="truncate">{c.name}</span><span className="text-text-tertiary tabular-nums">· {c.people.length + c.agents.length}</span>
            </button>
          </span>
          <button type="button" aria-label={t("Notifications")} title={t("Notifications")} onClick={() => setState({ open: ["notifications"], active: "notifications", expanded: false, profile: false }, "push")} className="ms-auto flex size-8 cursor-pointer items-center justify-center rounded-md text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiNotification3Line className="size-5" aria-hidden /></button>
          <button type="button" aria-label={t("Members")} title={t("Members")} onClick={() => setState({ open: ["members"], active: "members", expanded: false, profile: false }, "push")} className="flex size-8 cursor-pointer items-center justify-center rounded-md text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiGroupLine className="size-5" aria-hidden /></button>
          <button type="button" aria-label={t("More")} className="flex size-8 cursor-pointer items-center justify-center rounded-md text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiMore2Line className="size-5" aria-hidden /></button>
        </header>
      }
      overlay={<SettingsModal key={settings ?? "closed"} open={!!settings} initial={settings ?? "account"} onClose={() => setSettings(null)} />}
      center={
        <>
          {c.goal && (
            <div className="mx-3 flex shrink-0 items-center gap-2 rounded-2xl bg-background-tertiary-default px-3 py-2 text-[14px] leading-5 lg:mx-auto lg:w-full lg:max-w-[760px]">
              <RiPushpinLine className="size-4 shrink-0 text-foreground-icon-secondary" aria-hidden />
              <span className="font-medium text-text-primary">{c.goal.title}{c.goal.due ? ` · ${c.goal.due}` : ""}</span>
              {c.goal.line && <span className="min-w-0 truncate text-text-tertiary max-sm:hidden">{c.goal.line}</span>}
            </div>
          )}
          {mentionNote && (
            <div role="status" className="mx-3 mt-2 flex shrink-0 items-center gap-2 rounded-2xl bg-background-primary-default px-3 py-2 text-[14px] leading-5 ring-1 ring-inset ring-border-button-default lg:mx-auto lg:w-full lg:max-w-[760px]">
              <Initials id={mentionNote.from} size={22} /><span className="min-w-0 flex-1 text-text-secondary"><span className="font-medium text-text-primary">{t("{value1} mentioned you", { value1: nameOf(mentionNote.from) })}</span>{t(" · also sent to {value1}", { value1: ME.email })}</span>
            </div>
          )}
          <div className="relative min-h-0 flex-1">
            <div ref={scroller} className="h-full overflow-x-hidden overflow-y-auto">
              {c.msgs.length === 0 ? (
                <div className="flex min-h-full w-full flex-col"><EmptyChat agent={faces[0] ?? agents[0]!} faces={faces} title={t("{value1}. Say hello to the team.", { value1: c.name })} line={t("@ a person to notify them, @ an agent to ask it. Agents post approvals, hand-offs and wins here.")} /></div>
              ) : (
                <div ref={content} {...chatLog(c.name)} className="mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
                  <Earlier c={c} names={names} pages={earlier} setPages={setEarlier} />
                  <DayChip>{t("This week")}</DayChip>
                  <Thread c={c} msgs={c.msgs} names={names} />
                </div>
              )}
            </div>
          </div>
          <Composer c={c} placeholder={t("Message {value1} · @ to mention", { value1: c.name })} />
        </>
      }
    />
  );
}

