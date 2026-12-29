"use client";
import { t, tx, msg } from "@/lib/i18n";
// Typed asks in every agent's chat, the way Chief does them (components/agent-frame/ask.ts): for a real company, every
// typed message goes to the agent's AI turn (their Claude Code in the Mac app, else the company AI) and its answer shows
// in place, as Chief's chat shows it: the words as they arrive, the step it's on, Stop and Continue, an Approve card,
// "Noted · Undo", and the next step when the AI couldn't answer. The demo keeps each agent's own scripted answers.
import { createContext, Fragment, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { Markdown } from "@/components/agent-ui/kit/markdown";
import { askAi, claimSend, dropPending, newSendKey, pendingLine, resendPending, sendFilesTo, useAsks, useLive, useOutbox, useSendClaims, type Pending, type Turn } from "./ask";
import type { Attached } from "@/components/agent-ui/kit";
export { sendFilesTo } from "./ask";
import { liveCompany } from "./frame-api";
import { askShown, savedLines, useNow, useSavedHistory } from "./chat";
import { savedJobs, withoutSaved } from "./chat-sync";
import { chatOwner, useKeptChat } from "./past-chats";
import type { ChiefAsk } from "@/contracts/frame";
import { CardView } from "./cards";
import { useReveal, wasWatched, watch } from "./reveal";
import { Working } from "./steps-card";
import type { AgentKey } from "./registry";

/** True for a real company's session: typed asks go to the AI instead of the demo's scripted answers. */
export const asksLive = () => !!liveCompany();

/** A slash command ("/keyword plan"): the words after the slash, else null. Only these (and clicks) run shortcuts. */
export const slashCommand = (text: string): string | null => (/^\/\S/.test(text.trim()) ? text.trim().slice(1).trim() : null);

/** The jobs a chat already shows as their own turns (its saved messages): a Continue's answer shown under the answer
 *  it carries on (while it's being sent and answered) goes from there once the chat has it as its own turn, so it never
 *  shows twice. Every chat that draws AskReply gives it this set. */
export const ShownJobs = createContext<ReadonlySet<string>>(new Set());
export function WithShownJobs({ jobs, children }: { jobs: ReadonlySet<string>; children: ReactNode }) {
  return <ShownJobs.Provider value={jobs}>{children}</ShownJobs.Provider>;
}

/** One ask's answer as it arrives: the streamed words and the step, Stop, then the answer with its cards (Approve,
 *  Noted · Undo, Continue after a Stop, the fix when the AI couldn't answer). `id` empty: still being sent. */
export function AskReply({ id, chatId, agent = "chief", saved }: { id: string; /** The chat it's in: its asks load as one (none drop off). */ chatId?: string; agent?: string; /** What the saved chat has of it (an older answer's Approve or Continue), when the live list doesn't. */ saved?: ChiefAsk }) {
  const a = useAsks(chatId).get(id) ?? saved;
  const running = !id || !a || a.state === "thinking";
  const live = useLive(id || undefined, !!id && running);
  const now = useNow(running);
  // Watched from the start: its words flow in evenly, the end of them too once it has finished.
  if (id && running) watch(id);
  const watched = !!id && wasWatched(id);
  const over = !!a && a.state === "done";
  const flow = useReveal(watched ? id : undefined, over ? pendingLine(a) : live.text, over);
  // Continue after a Stop (the Continue chip sends "agent-frame:continue" with this ask's id): a new ask carries on.
  const [next, setNext] = useState<string | null>(null);
  const [cont, setCont] = useState<"" | "sending" | "failed">("");
  const key = useRef(newSendKey());
  const inChat = useContext(ShownJobs);
  const claimed = useRef(false);
  useEffect(() => {
    if (!id) return;
    const f = (e: Event) => {
      if ((e as CustomEvent<string>).detail !== id) return;
      setCont("sending");
      if (!claimed.current) { claimed.current = true; claimSend(key.current, true); }
      askAi(agent, msg("Continue"), [], chatId, key.current, { continueFrom: id }).then((n) => { setNext(n); setCont(n ? "" : "failed"); }, () => setCont("failed"));
    };
    window.addEventListener("agent-frame:continue", f); return () => window.removeEventListener("agent-frame:continue", f);
  }, [id, agent, chatId]);
  // This screen shows its Continue while it's here; once it's gone, the chat shows it (from the outbox, then saved).
  useEffect(() => { const k = key.current; return () => { if (claimed.current) claimSend(k, false); }; }, []);
  const shown = id ? askShown(agent as AgentKey, a, now, id, running || (over && watched && flow.busy) ? { ...live, text: flow.text, busy: over && flow.busy } : undefined) : [{ from: agent as AgentKey, thinking: msg("Thinking") }];
  return (
    <div className="flex flex-col gap-3">
      {shown.map((m, i) => ("you" in m ? null : <Fragment key={i}>
        {/* The same bubble as the Chief's answers (kit AgentMsg), in every agent (LinkedIn, Newsletter, PR,
            Creatives and Ads answers had none). */}
        {m.say !== undefined && (Array.isArray(m.say) ? m.say : [m.say]).some((x) => x.trim()) && <div data-answer="" className="flex w-fit max-w-[520px] min-w-0 flex-col gap-3 rounded-[20px] bg-background-tertiary-default p-3 has-[table]:max-w-full"><Markdown text={(Array.isArray(m.say) ? m.say : [m.say]).join("\n\n")} className="text-[14px] leading-5 text-text-primary" /></div>}
        {m.thinking && <Working status={tx(m.thinking)} work={m.work ?? { items: [] }} />}
        {m.card && <CardView c={m.card} />}
      </Fragment>))}
      {next && !inChat.has(next) && <AskReply id={next} chatId={chatId} agent={agent} />}
      {cont === "sending" && <p className="text-body-regular text-text-tertiary" role="status">{t("Thinking")}</p>}
      {cont === "failed" && <p className="text-body-regular text-text-secondary">{t("I couldn't send that. Check your connection and ask again.")}</p>}
    </div>
  );
}

/** Messages that hold an ask's answer, keyed by the placeholder they replace: send(), then render `reply(m)` in place of
 *  the placeholder (the whole answer: words as they come, Stop, Approve, Continue). The chat is the one kept for this
 *  company, person and agent (`useKeptChat`): leaving and coming back shows it again, its saved messages in `history`
 *. `fresh`: New chat, a new chat on the server. */
export function useAskMessages<M extends object>(agent: string, fresh = false) {
  const chat = useKeptChat(agent, fresh);
  const chatId = chat.id;
  // Every chat of a real company reads its saved messages and catches up with the server.
  const saved = useSavedHistory(chatId, asksLive(), { agent, reopened: chat.reopened });
  const [ids, setIds] = useState(() => new Map<M, string>());
  const keys = useRef(new Map<string, string>());
  // Sends waiting and their retry ids belong to one chat of one company and person.
  const ident = `${chatOwner()}|${chatId}`;
  const was = useRef(ident);
  if (was.current !== ident) { was.current = ident; keys.current = new Map(); }
  useEffect(() => { setIds(new Map()); }, [ident]);
  const claim = useSendClaims(ident);
  const here = useRef(ident); here.current = ident;
  /** `onFail`: it didn't reach the server (the same send id goes with a retry, so a send that did get through never
   *  runs twice). `history`: the conversation on screen before it. */
  const send = (text: string, placeholder: M, onNoAi?: () => void, history: Turn[] = [], onFail?: (why: string) => void) => {
    const key = keys.current.get(text) ?? newSendKey();
    keys.current.delete(text);
    // Kept before it goes: the screen left while it's on its way still reopens this chat, with its answer.
    chat.keep();
    claim(key);
    setIds((m) => new Map(m).set(placeholder, ""));
    void askAi(agent, text, history, chatId, key).then(
      (id) => { if (id) setIds((m) => new Map(m).set(placeholder, id)); else { setIds((m) => { const n = new Map(m); n.delete(placeholder); return n; }); onNoAi?.(); } },
      (e: Error) => { keys.current.set(text, key); setIds((m) => { const n = new Map(m); n.delete(placeholder); return n; }); onFail?.(e?.message ?? ""); },
    );
  };
  /** A failed send given up (Discard): its send id goes too, and its kept copy. */
  const discard = (text: string) => { const k = keys.current.get(text); if (k) dropPending(k); keys.current.delete(text); };
  /** Files attached to a question go to the chat they were attached in: when they're in and
   *  this chat is still the one on screen, `ask` sends it here; when another chat was opened meanwhile, it goes to its
   *  own chat (shown there, from the outbox). */
  const sendFiles = (text: string, att: Attached[], ask: (full: string) => void, failed: (e: Error) => void) => {
    const from = ident;
    sendFilesTo({ claim, agent, chatId, text, att, stillHere: () => here.current === from, here: ask, failedHere: failed });
  };
  const jobs = savedJobs(saved.rows);
  /** The answer for a placeholder message, else undefined. */
  const reply = (m: M) => (ids.has(m) ? <WithShownJobs jobs={jobs}><AskReply id={ids.get(m)!} chatId={chatId} agent={agent} /></WithShownJobs> : undefined);
  /** The words of answered asks, for the conversation sent with the next question. */
  const asks = useAsks(chatId);
  const said = (m: M): string | undefined => { const id = ids.get(m); const a = id ? asks.get(id) : undefined; return a?.state === "done" ? pendingLine(a) : undefined; };
  /** The chat's saved messages, oldest first: words, and answers still going or waiting as their whole reply. */
  const history = savedLines(saved.rows, agent as AgentKey).map((l) => ("job" in l ? { node: <WithShownJobs jobs={jobs}><AskReply id={l.job} chatId={chatId} agent={agent} saved={l.saved} /></WithShownJobs> } : l));
  /** What this window added, less what the server already has (shown in `history`, once): an answer's placeholder
   *  whose job is saved goes, with the question just before it; a send on its way, Not sent and local cards stay. */
  const unsaved = (typed: M[]) => withoutSaved(typed, (m) => { const id = ids.get(m); return id || undefined; }, (m) => "you" in m, jobs);
  /** Sends of this chat this screen doesn't show itself (a reload or restart while they waited, or the screen was
   *  left): after what's said here, until the saved messages have them. */
  const restored = pendingLines(useOutbox(agent, chatId, asksLive(), jobs), agent, chatId, jobs);
  return { send, sendFiles, reply, said, discard, chatId, history, saved, unsaved, restored, reopened: chat.reopened };
}

/** Kept sends (the outbox) as chat lines: the question, then its answer as it goes (Thinking until the server has it),
 *  or Not sent with Retry (the same send id) and Discard. A Continue shows no question of its own. */
export function pendingLines(list: Pending[], agent: string, chatId: string, jobs: ReadonlySet<string>): ({ you: string } | { node: ReactNode })[] {
  return list.flatMap((p) => [
    ...(p.continueFrom ? [] : [{ you: p.text }]),
    { node: <WithShownJobs jobs={jobs}><PendingReply p={p} agent={agent} chatId={chatId} /></WithShownJobs> },
  ]);
}
function PendingReply({ p, agent, chatId }: { p: Pending; agent: string; chatId: string }) {
  if (p.state === "uploading") return <p className="text-body-regular text-text-tertiary" role="status">{t("Uploading…")}</p>;
  if (p.state === "sent" && p.job) return <AskReply id={p.job} chatId={chatId} agent={agent} />;
  if (p.state === "failed") return <CardView c={{ k: "not-sent", text: p.text, reason: p.reason || undefined, onRetry: () => resendPending(p), onDiscard: () => dropPending(p.key) }} />;
  return <AskReply id="" chatId={chatId} agent={agent} />;
}

/** Restore a failed send's words into the box only when the box is still as the send left it (empty): a question typed
 *  since is never replaced. */
export function restoreIfUntouched(current: string, text: string, setInput: (v: string) => void) {
  if (!current.trim()) setInput(text);
}
