"use client";
import { noPictures } from "@/components/agent-frame/attach";
import { useHandedAsk } from "@/components/agent-frame/suggestions-panel";
import { useChatOwner } from "@/components/agent-frame/owner";
import { t, tx } from "@/lib/i18n";
// A media agent's chat: grey bubbles with kit cards and our own cards, picture cards and chips in a fresh chat, the
// composer (Asks before spending · spent today · Run a flow · mic · send). Typed words route to demo answers, flows start
// from the menu, the Flows panel, Work or a picture card ("media:flow" event), so the thread is clickable end to end.
import { useAgentInbox, useArrivalSlots } from "@/components/agent-frame/inbox";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";
import { chatLog } from "@/components/agent-ui/kit/chat";
import { AgentMsg, afterYou, DayChip, EmptyChat, PromptBar, routeAsk, UserMsg, type AgentDef, type BlobState, useDraft, useKeptScroll, useFollow } from "@/components/agent-ui/kit";
import { CardView, type CardSpec } from "@/components/agent-frame/cards";
import { agentOf, emptyFor, type AgentKey } from "@/components/agent-frame/registry";
import { DidYouMean } from "./cards";
import { AskReply, asksLive, pendingLines, restoreIfUntouched, sendFilesTo, slashCommand, WithShownJobs } from "@/components/agent-frame/ask-reply";
import { askAi, dropPending, newSendKey, openingThenSaved, turnsOf, useOutbox, useSendClaims } from "@/components/agent-frame/ask";
import { chatOwner } from "@/components/agent-frame/owner";
import { useKeptChat } from "@/components/agent-frame/past-chats";
import { savedLines, useSavedHistory, LoadEarlier } from "@/components/agent-frame/chat";
import { savedJobs, withoutSaved } from "@/components/agent-frame/chat-sync";
import type { MediaSpec, MMsg } from "./types";

const asDef = (k: AgentKey): AgentDef => { const a = agentOf(k)!; return { id: a.key, name: a.name, tint: a.tint, href: a.href, preview: "" }; };

/** Start a flow in this agent's chat from anywhere in the frame (Flows panel, Work, a card). */
export const startFlow = (id: string) => window.dispatchEvent(new CustomEvent("media:flow", { detail: id }));
/** Post messages into the chat from a card or an artifact (a card's button that moves the flow on). */
export const postMsgs = (msgs: MMsg[]) => window.dispatchEvent(new CustomEvent("media:post", { detail: msgs }));

type Run = { you: string } | { from: AgentKey; say: string[]; items: ReactNode[]; face?: BlobState; hear?: CardSpec };
function runs(msgs: MMsg[], fallback: AgentKey): Run[] {
  const out: Run[] = [];
  msgs.forEach((m, i) => {
    if ("you" in m) { out.push({ you: m.you }); return; }
    const from = m.from ?? fallback;
    if (m.card?.k === "hear" && !m.say && !m.node) { out.push({ from, say: [], items: [], hear: m.card }); return; }
    const item = m.node ?? (m.card ? <CardView key={i} c={m.card} /> : null);
    const say = m.say === undefined ? [] : Array.isArray(m.say) ? m.say : [m.say];
    const last = out.at(-1);
    // One card per agent message (calm pass): a card joins the previous message only if that message has none yet.
    if (last && !("you" in last) && !last.hear && last.from === from && !say.length && !last.items.length) { if (item) last.items.push(<div key={i} className="contents">{item}</div>); if (m.face) last.face = m.face; return; }
    out.push({ from, say, items: item ? [<div key={i} className="contents">{item}</div>] : [], face: m.face });
  });
  return out;
}

export function MediaChat({ spec, greeting, msgs, offline, attachMenu, empty }: { spec: MediaSpec; greeting: MMsg[]; msgs: MMsg[]; offline?: boolean; attachMenu?: boolean; /** A new chat: the kit's centred empty state until the first message. */ empty?: boolean }) {
  const [mine, setTyped] = useState<MMsg[]>([]);
  // The chat kept for this company, person and agent: leaving and coming back shows it again, with its saved
  // messages and its answers' Stop, Approve and Continue; New chat (`empty`) starts a new one.
  const kept = useKeptChat(spec.key, !!empty);
  const chatId = kept.id;
  // Every chat of a real company reads its saved messages and catches up with the server: what
  // this window said that the server now has shows once, from the server; a send on its way or Not sent stays.
  const savedRows = useSavedHistory(chatId, asksLive(), { agent: spec.key, reopened: kept.reopened });
  const jobs = savedJobs(savedRows.rows);
  const typed = withoutSaved(mine, (m) => ("you" in m ? undefined : m.job), (m) => "you" in m, jobs);
  // The sends this screen shows itself, for this chat (another chat, or leaving, lets the outbox show them).
  const ident = `${chatOwner()}|${chatId}`;
  const claim = useSendClaims(ident);
  const here = useRef(ident); here.current = ident;
  // Sends of this chat kept from before a reload or restart, until the server has them.
  const restored = pendingLines(useOutbox(spec.key, chatId, asksLive(), jobs), spec.key, chatId, jobs).map((l): MMsg => ("node" in l ? { from: spec.key as AgentKey, say: "", node: l.node } : l));
  const shownChat = useRef(chatId);
  useEffect(() => { if (shownChat.current !== chatId) { shownChat.current = chatId; setTyped([]); } }, [chatId]);
  const failed = useRef(new Map<string, string>());
  const [input, setInput] = useDraft(spec.key); // kept per agent while you visit others
  const inputRef = useRef(input); inputRef.current = input;
  const scroller = useRef<HTMLDivElement>(null);
  useKeptScroll(`chat:${spec.key}`, scroller);
  const key = spec.key as AgentKey;
  const saved = savedLines(savedRows.rows, key).map((l): MMsg => ("job" in l ? { from: key, say: "", node: <WithShownJobs jobs={jobs}><AskReply id={l.job} chatId={chatId} agent={key} saved={l.saved} /></WithShownJobs> } : "you" in l ? l : { from: key, say: l.say }));
  const flowMsgs = (id: string): MMsg[] => {
    const f = spec.flows.find((x) => x.id === id); if (!f) return [];
    // A flow the AI does with its own tools: its words go to the AI as the person's ask.
    if (f.toAi) { setTimeout(() => ref.current.ask(tx(f.ask), "chip"), 0); /* ui-timer: after this render */ return []; }
    return [{ you: f.ask }, ...spec.start(id)];
  };
  // The opening is for a new chat only, never added into a conversation.
  const all = [...openingThenSaved(saved.length && kept.reopened ? [] : greeting, saved), ...msgs, ...typed, ...restored];
  const inbox = useAgentInbox(key, () => scroller.current?.scrollTo({ top: scroller.current.scrollHeight }));
  const place = useArrivalSlots(inbox.arrivals);   // what an agent says while the chat is open stays in time order
  useFollow(scroller, typed.length, chatId);
  const ref = useRef({ setTyped, flowMsgs, ask: (_t: string, _how?: "typed" | "chip" | "retry") => {} });
  useEffect(() => {
    const f = (e: Event) => { const m = ref.current.flowMsgs((e as CustomEvent<string>).detail); if (m.length) ref.current.setTyped((p) => [...p, ...m]); };
    const g = (e: Event) => ref.current.setTyped((p) => [...p, ...(e as CustomEvent<MMsg[]>).detail]);
    const h = (e: Event) => ref.current.ask((e as CustomEvent<string>).detail, "chip");
    // The Flows library (frame) starts this agent's flow on this page.
    const r = (e: Event) => { const d = (e as CustomEvent<{ agent?: string; local?: string }>).detail; if (d?.agent === spec.key && d.local) { const m = ref.current.flowMsgs(d.local); if (m.length) ref.current.setTyped((p) => [...p, ...m]); } };
    window.addEventListener("agent:run-flow", r);
    window.addEventListener("media:flow", f); window.addEventListener("media:post", g); window.addEventListener("media:ask", h); window.addEventListener("agent-frame:ask", h);
    return () => { window.removeEventListener("media:flow", f); window.removeEventListener("media:post", g); window.removeEventListener("media:ask", h); window.removeEventListener("agent-frame:ask", h); window.removeEventListener("agent:run-flow", r); };
  }, [spec.key]);
  /** `how`: typed in the box, or a chip clicked on screen. A real company: typed words always go to the
   *  agent's AI with its tools, never lost or replaced by a screen; only a clicked chip or a slash command ("/plan the
   *  week") starts a flow or opens a screen. */
  const send = (raw: string, how: "typed" | "chip" | "retry" | "file" = "typed") => {
    const localT = raw.trim(); if (!localT) return; if (how === "typed") setInput("");
    if (asksLive()) {
      const cmd = how === "chip" ? localT : how === "retry" ? null : slashCommand(localT);
      if (cmd !== null) {
        const named = spec.flows.find((f) => cmd.toLowerCase() === f.name.toLowerCase() || cmd.toLowerCase() === f.ask.toLowerCase());
        if (named) { setTyped((p) => [...p, ...flowMsgs(named.id)]); return; }
        const hit = /^(open|show)\s+/i.test(cmd) || how === "typed" ? routeAsk(cmd.replace(/^(open|show)\s+/i, ""), spec.key).hit : undefined;
        if (hit) { setTyped((p) => [...p, { you: localT }, { from: key, say: t("Opening {value1}.", { value1: hit.label }) }]); hit.go(); return; }
      }
      const wait: MMsg = { from: key, say: "", node: <AskReply id="" chatId={chatId} agent={key} /> }, you: MMsg = { you: localT };
      setTyped((p) => [...p, you, wait]);
      const sendKey = failed.current.get(localT) ?? newSendKey(); failed.current.delete(localT);
      claim(sendKey);
      kept.keep(); // before it goes: the chat reopens even if the screen is left while it's on its way
      void askAi(key, localT, turnsOf(all), chatId, sendKey).then(
        (id) => setTyped((p) => p.map((m) => (m === wait ? (id ? { from: key, say: "", job: id, node: <WithShownJobs jobs={jobs}><AskReply id={id} chatId={chatId} agent={key} /></WithShownJobs> } : { from: key, say: t("Your AI didn't take that. Check Settings › Your AI, then send it again."), card: { k: "ai-fix", why: "account" } }) : m))),
        // Not sent: the words stay as a message with Retry (same send id) and Discard, nothing
        // left saying Thinking; back in the box only when nothing was typed there since.
        (e: Error) => {
          failed.current.set(localT, sendKey);
          const card: MMsg = { from: key, card: { k: "not-sent", text: localT, reason: e?.message || undefined,
            onRetry: () => { setTyped((p) => p.filter((m) => m !== card && m !== you)); ref.current.ask(localT, "retry"); },
            onDiscard: () => { failed.current.delete(localT); dropPending(sendKey); setTyped((p) => p.filter((m) => m !== card)); } } };
          setTyped((p) => p.map((m) => (m === wait ? card : m)));
          restoreIfUntouched(inputRef.current, localT, setInput);
        });
      return;
    }
    // The demo company (no AI): typed words route to its scripted answers.
    const named = spec.flows.find((f) => localT.toLowerCase() === f.name.toLowerCase() || localT.toLowerCase() === f.ask.toLowerCase());
    if (named) { setTyped((p) => [...p, ...flowMsgs(named.id)]); return; }
    const r = spec.route(localT);
    if (r) { setTyped((p) => [...p, { you: localT }, ...r]); return; }
    // Typed asks (pattern 8): a clear hit runs; anything else gets "Did you mean:" with the 3 closest (never "I can't").
    const { hit, closest } = routeAsk(localT, spec.key);
    if (hit) { setTyped((p) => [...p, { you: localT }, { from: key, say: t("Opening {value1}.", { value1: hit.label }) }]); hit.go(); return; }
    setTyped((p) => [...p, { you: localT }, { from: key, say: t("Did you mean:"), node: <DidYouMean items={closest.slice(0, 3)} /> }]);
  };
  const sendRef = useRef(send); sendRef.current = send;
  const owner = useChatOwner();
  useHandedAsk(spec.key, !!owner || !asksLive(), (x) => sendRef.current(x, asksLive() ? "retry" : "chip"));

  ref.current = { setTyped, flowMsgs, ask: send };
  // Arrived from the Flows library on another page (?run=<flow>): start it here, once.
  const ran = useRef(false);
  useEffect(() => {
    if (ran.current) return; ran.current = true;
    const run = new URLSearchParams(window.location.search).get("run"); if (!run) return;
    const m = ref.current.flowMsgs(run.replace(`${spec.key}.`, "")); if (m.length) ref.current.setTyped((p) => [...p, ...m]);
  }, [spec.key]);
  return (
    <>
      <div className="relative min-h-0 flex-1">
        <div ref={scroller} className="h-full overflow-x-hidden overflow-y-auto">
          {empty && typed.length === 0 && saved.length === 0 && restored.length === 0 ? (
            <div className="flex min-h-full w-full flex-col"><EmptyChat agent={asDef(key)} {...emptyFor(key)} /></div>
          ) : <div {...chatLog()} className="mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            <DayChip />
            <LoadEarlier saved={savedRows} />
            {[all.slice(0, all.length - typed.length - restored.length), all.slice(all.length - typed.length - restored.length)].map((part, n) => <Fragment key={n}>
              {n === 1 && inbox.history}
              {(() => { const rr = runs(part, key); const sl = n === 1 ? place(rr.length) : null; return <>{rr.map((r, i, rs) => <Fragment key={i}>{sl?.at(i)}{"you" in r ? <UserMsg key={i} text={r.you} /> : r.hear ? <CardView key={i} c={r.hear} /> : (
                <AgentMsg key={i} agent={asDef(r.from)} named={r.from !== key} face={r.face} text={r.say.map((line) => tx(line))} actions={r.say.length > 0 && afterYou(rs, i)}>
                  {r.items.length > 0 && r.items}
                </AgentMsg>
              )}</Fragment>)}{sl?.late}</>; })()}
            </Fragment>)}
          </div>}
        </div>
      </div>
      {/* "+" opens the kit's attachment menu (a file, a spreadsheet, a picture, plus this agent's own items); flows open only
          from the sidebar's store button or by typing. */}
      <PromptBar suggest noPicture={noPictures(asksLive())} value={input} onChange={setInput} offline={offline} placeholder={spec.placeholder ? tx(spec.placeholder) : undefined} attachItems={asksLive() ? [] : spec.attach} initialMenu={attachMenu}
        onSend={(attached) => {
          // A real company's files: sent to the app first, then the question names them for the agent to read.
          if (attached.length && asksLive()) {
            const words = input; setInput("");
            // Bound to this chat: another chat opened while they upload gets nothing of it.
            const from = here.current;
            const up: MMsg = { from: key, say: t("Uploading {names}…", { names: attached.map((a) => a.name).join(", ") }) };
            setTyped((p) => [...p, up]);
            sendFilesTo({ claim, agent: key, chatId, text: words, att: attached, stillHere: () => here.current === from,
              here: (full) => { setTyped((p) => p.filter((m) => m !== up)); sendRef.current(full, "file"); },
              failedHere: (e) => setTyped((p) => [...p.filter((m) => m !== up), { you: [words.trim(), ...attached.map((a) => t("Attached {name}", { name: a.name }))].filter(Boolean).join("\n") }, { from: key, say: e.message }]) });
            return;
          }
          if (attached.length) setTyped((p) => [...p, { you: [input.trim(), ...attached.map((a) => t("Attached {name}", { name: a.name }))].filter(Boolean).join("\n") }, { from: key, say: spec.onAttach?.(attached.map((a) => a.kind)) ?? (attached.length > 1 ? t("Got {names}. I'll use them for what you asked.", { names: attached.map((a) => a.name).join(", ") }) : t("Got {names}. I'll use it for what you asked.", { names: attached.map((a) => a.name).join(", ") })) }]);
          if (attached.length) { setInput(""); return; }
          send(input);
        }} />
    </>
  );
}
