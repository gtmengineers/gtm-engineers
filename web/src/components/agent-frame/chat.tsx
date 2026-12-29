"use client";
import { noPictures } from "./attach";
import { answeredInstead } from "./plan-words";
import { t, tn, tx, msg } from "@/lib/i18n";
// The chat for the Chief of staff and the agents that don't have their own yet: a thread of grey bubbles with the kit
// cards, the composer (Asks before spending · spent today · Run a flow · mic · send). Typed words route to a scene's
// cards in demo mode, so the thread is clickable end to end.
import { takeAsk } from "./suggestions-panel";
import { agentViews } from "@/components/agent-ui/kit/patterns/pins";
import { Fragment, useEffect, useRef, useState } from "react";
import { AgentMsg, afterYou, chatLog, DayChip, EmptyChat, routeAsk, greetingLine, PromptBar, UserMsg, useFrame, type AgentDef, type Attached, type BlobState, useDraft, useFollow, useKeptScroll } from "@/components/agent-ui/kit";
import { CardView, type CardSpec } from "./cards";
import { session } from "./frame-api";
import { openingLeft } from "./opening";
import { askAi, dropPending, isNote, newSendKey, sendFilesTo, pendingLine, resendPending, turnsOf, useAsks, useLive, useOutbox, useSendClaims, type Pending } from "./ask";
import { chatOwner, keepChat } from "./past-chats";
import { useReveal, wasWatched } from "./reveal";
import { Working, type Work } from "./steps-card";
import { keepSteps, keptSteps, stepLine } from "./steps";
import { adapter } from "@/lib/data";
import type { ChatMsgRow, ChiefAsk } from "@/contracts/frame";
import { chatIntent } from "@/lib/chat-intent";
import { isLive } from "@/lib/data/api";
import { everyVisible } from "@/lib/poll";
import { mergeRows, savedJobs, useChatSync, withoutSaved } from "./chat-sync";
import { AGENTS, agentOf, flowById, type AgentKey, type FlowDef } from "./registry";
import type { Msg, Scene } from "./scenes";
import { Typed } from "./typing";
import { LoadFailed, Primary, Skeleton } from "./ui";
import { useAgentInbox, useArrivalSlots } from "./inbox";

const asDef = (k: AgentKey, face?: BlobState): AgentDef & { face?: BlobState } => { const a = agentOf(k)!; return { id: a.key, name: a.name, tint: a.tint, href: a.href, preview: "", face }; };

type Run = { you: string } | { from: AgentKey; say: string[]; cards: CardSpec[]; face?: BlobState; hear?: CardSpec; thinking?: string; work?: Work };
/** Consecutive messages from one agent become one run: one name line under them (the bar). A bare hear line stands alone. */
function runs(msgs: Msg[], fallback: AgentKey = "chief"): Run[] {
  const out: Run[] = [];
  for (const m of msgs) {
    if ("you" in m) { out.push({ you: m.you }); continue; }
    const from = m.from ?? fallback;
    if ((m.card?.k === "hear" || m.card?.k === "steps" || m.card?.k === "first-run") && !m.say) { out.push({ from, say: [], cards: [], hear: m.card }); continue; }
    const last = out.at(-1);
    const say = m.say === undefined ? [] : Array.isArray(m.say) ? m.say : [m.say];
    if (m.thinking) { out.push({ from, say: [], cards: [], thinking: m.thinking, work: m.work }); continue; }
    if (last && !("you" in last) && !last.hear && last.from === from && !say.length) { if (m.card) last.cards.push(m.card); if (m.face) last.face = m.face; continue; }
    out.push({ from, say, cards: m.card ? [m.card] : [], face: m.face });
  }
  return out;
}

/** Marks the "Did you mean" answer: where an AI is available, the ask goes to it instead (ask.ts). */
const FALLBACK = "?";

/** The flow a typed message picks: its exact name or starter; with `loose` (demo only), any message naming it. */
function flowNamed(lower: string, agent: AgentKey, loose: boolean): FlowDef | undefined {
  const said = lower.trim().replace(/\s+/g, " ");
  return (agent === "chief" ? AGENTS.flatMap((a) => a.flows) : agentOf(agent)!.flows).find((f) => said === f.name.toLowerCase() || said === f.ask.toLowerCase() || (loose && said.includes(f.name.toLowerCase())));
}

/** How a message came in: typed in the box, or a chip / menu item clicked on screen. */
/** "file": a question with attached files, sent once they are in (the box was cleared when it was typed). */
export type How = "typed" | "chip" | "file";

/** The shortcut a chip click or a slash command runs (an exact flow, or "Open <screen>"), else nothing. */
function shortcut(cmd: string, agent: AgentKey, how: How): Msg[] | null {
  const said = cmd.trim(); if (!said) return null;
  const named = flowNamed(said.toLowerCase(), agent, false);
  if (named) return flowMsgs(named, agent);
  // "Open …" chips and "/open …" commands open that screen; another chip or command is for the AI.
  const open = /^(open|show)\s+/i.test(said);
  if (!open && how === "chip") return null;
  const routed = routeAsk(said.replace(/^(open|show)\s+/i, ""), agent);
  if (!routed.hit) return null;
  if (routed.hit.id === "frame:share-table") {
    const detail: { done?: boolean } = {}; window.dispatchEvent(new CustomEvent("table:share", { detail }));
    return [{ from: agent, say: detail.done ? t("Copied a read-only link to the table on screen.") : t("No table is open. Open one, then ask again.") }];
  }
  const hit = routed.hit; setTimeout(() => hit.go(), 0); /* ui-timer: open it after this reply renders */
  return [{ from: agent, say: t("Opening {value1}.", { value1: hit.label }) }];
}

/** What a message does. A real company: every typed message goes to the agent's AI turn with its tools, and
 *  is never lost or replaced by a screen; only a chip or menu item clicked on screen, or a slash command ("/open work",
 *  "/<flow name>"), runs a shortcut. The demo company has no AI: its typed words route to the scene's cards. */
function route(text: string, agent: AgentKey, how: How = "typed"): Msg[] {
  const said = { you: text } as Msg;
  if (isLive("frame.session")) {
    const cmd = how === "chip" ? text : /^\/\S/.test(text.trim()) ? text.trim().slice(1) : null;
    const ran = cmd === null ? null : shortcut(cmd, agent, how);
    if (ran) return [said, ...ran];
    return [said, { from: agent, say: t("Your AI didn't take that. Check Settings › Your AI, then send it again."), card: { k: "ai-fix", why: "account" }, ask: FALLBACK }];
  }
  return demoRoute(text, agent);
}

/** Demo routing for typed words (Chief of staff, F4): flow names, numbers, spend, board, review, invite, else closest. */
function demoRoute(text: string, agent: AgentKey): Msg[] {
  const translationValue = text.toLowerCase();
  const said = { you: text } as Msg;
  const named = flowNamed(translationValue, agent, true);
  if (named) return [said, ...flowMsgs(named, agent)];
  // Typed asks go through the shared intent router (pattern 8): a clear match runs, anything else gets "Did you mean".
  const routed = routeAsk(text, agent);
  // "Share this table": the table on screen shares itself; with none open, the views that hold tables.
  if (routed.hit?.id === "frame:share-table") {
    const detail: { done?: boolean } = {}; window.dispatchEvent(new CustomEvent("table:share", { detail }));
    if (detail.done) return [said, { from: agent, say: t("Copied a read-only link to the table on screen.") }];
    return [said, { from: agent, say: t("No table is open. Did you mean one of these? Open it, then ask again."), card: { k: "suggest", items: [...agentViews(agent).map((v) => v.label), msg("Library")].slice(0, 4) } }];
  }
  const greeting = /^(hi|hello|hey|thanks|thank you)\b/.test(translationValue);
  // Only a short "open …" opens a screen; a question goes to the AI, the screen offered beside the answer.
  const intent = chatIntent(text);
  if (routed.hit && !greeting && intent === "open") { const hit = routed.hit; setTimeout(() => hit.go(), 0); /* ui-timer: open it after this reply renders */ return [said, { from: agent, say: t("Opening {value1}.", { value1: hit.label }) }]; }
  const offer = routed.hit ? [routed.hit, ...routed.closest] : routed.closest;
  const didYouMean: Msg = { from: agent, say: t("Did you mean:"), card: { k: "suggest", items: offer.map((i) => i.label) }, ask: FALLBACK };
  // no "Open …" chip anywhere; the screen is named in the words (a real company's AI links it).
  const chip: Msg[] = intent === "ask" && routed.hit ? [{ from: agent, say: t("That's in {value1}.", { value1: routed.hit.label }) }] : [];
  if (agent !== "chief") return [said, didYouMean, ...chip];
  if (/how are we|results|pipeline|doing/.test(translationValue)) return [said, { from: "chief", say: "Good quarter so far: pipeline up 18%, ABM and Search lead.", card: { k: "results" } }];
  if (/spen|wallet|budget|cost/.test(translationValue)) return [said, { from: "chief", say: "$412.30 this month across agents. Search is the biggest at $186.", card: { k: "decide", title: "Open Activity", line: "Every run with its cost, schedules and the wallet.", primary: "Open Activity", open: "activity" } }];
  if (/board|plan/.test(translationValue)) return [said, { from: "chief", say: "Here's the board: 3 ideas, 2 planned, 2 in progress, 2 your turn.", card: { k: "decide", title: "Open the board", primary: "Open the board", open: "board" } }];
  if (/review|week/.test(translationValue)) return [said, { from: "chief", card: { k: "review" } }];
  // Always say something first: the same card again with no words reads as "it didn't hear me".
  if (/need|todo|to do|first|today|start/.test(translationValue)) return [said, { from: "chief", say: "Start at the top: these are in order of what's holding up the most work.", card: { k: "needs" } }];
  if (/invite|teammate/.test(translationValue)) return [said, { from: "chief", card: { k: "decide", title: "Invite a teammate", line: "Email, role, and what they can approve per agent.", primary: "Open Team" } }];
  if (/refresh|losing clicks/.test(translationValue)) return [said, ...flowMsgs(flowById("search.refresh")!, "chief")];
  if (/^(hi|hello|hey|thanks|thank you)\b/.test(translationValue)) return [said, { from: "chief", say: `${greetingLine(session().me.first)} Ask me anything about your marketing, or start any agent's flow.` }];
  return [said, didYouMean];
}

/** The Chief's ready-made plans: started by asking the Chief, never a canned card. */
const CHIEF_PLANS = new Set(["chief.content_system", "chief.video_system"]);

function flowMsgs(f: FlowDef, by: AgentKey): Msg[] {
  const owner = agentOf(f.agent)!;
  const card: CardSpec = { k: "flow", from: f.agent, name: f.name, steps: f.steps.map((s, i) => ({ ...s, s: i === 0 ? "now" : undefined })), line: f.agent === by ? f.line : t("{value1} runs it; you approve each step that costs money or goes out.", { value1: owner.name }), open: f.agent === by ? undefined : owner.href };
  const say = f.agent === by ? undefined : t("{value1} will do this.", { value1: owner.name });
  return [{ from: by, say, card }];
}

/** Asks still waiting for an answer (the clock only ticks while there are some). */
const pendingAsks = (typed: Msg[], asks: ReturnType<typeof useAsks>) => typed.some((m) => "ask" in m && m.ask && m.ask !== FALLBACK && (!asks.get(m.ask) || asks.get(m.ask)!.state === "thinking"));
export function useNow(on: boolean) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => (on ? everyVisible(() => setNow(Date.now()), 5000 /* ui-timer: the elapsed clock */) : undefined), [on]);
  return now;
}
/** An ask in the thread: the answer as it arrives (with the step it's on, or a retry's wait) while it works, never a
 *  give-up of its own: the server says how it's going. Stop keeps what it wrote; Continue picks it up. A stopped or
 *  interrupted answer offers Continue / Try again; a sign-in failure says where to sign in. */
export function askShown(from: AgentKey, a: ReturnType<ReturnType<typeof useAsks>["get"]>, now: number, id: string, live?: { text: string; note?: string; step?: string; steps?: string[]; retryIn?: number; quietFor: number; busy?: boolean }, latest = true): Msg[] {
  // The steps it took, in plain words: ticked off while it works, one folded line above the finished answer for the
  // rest of the visit.
  if (live?.steps?.length) keepSteps(id, live.steps);
  const steps = live?.steps?.length ? live.steps : keptSteps(id);
  const plain = (x: string) => stepLine(x).replace(/…$/, "");
  const all = [...new Set(steps.map(plain))];
  const stepMsg: Msg[] = all.length ? [{ from, card: { k: "steps", items: all } }] : [];
  // Its last words are still flowing in (`live.busy`): shown as an answer being written until they're all there.
  if (!a || a.state === "thinking" || live?.busy) {
    const waited = a?.at ? (now - Date.parse(a.at)) / 1000 : 0;
    const onNow = live?.step ? plain(live.step) : "";
    const text = live?.text.trim() ?? "";
    // The first short words may be a note before a tool: beside the steps until there's more of them.
    const note = text && isNote(text) && !live?.busy;
    const writing = !!text && !note;
    const status = live?.retryIn ? t("Your AI is busy: trying again in {value1} s", { value1: String(live.retryIn) })
      : (live?.quietFor ?? waited) > 180 ? t("This one's taking longer. You can carry on, I'll keep going")
      : onNow ? onNow
      : writing ? t("Writing")
      : waited > 45 ? t("Thinking this through") : t("Thinking");
    const work = { note: note ? text : writing ? undefined : live?.note, items: writing ? [] : all.filter((x) => x !== onNow), stop: a?.state === "thinking" ? id : undefined, since: a?.at };
    return [...(writing ? [...stepMsg, { from, say: [text] } as Msg] : []), ...(live?.busy && a && a.state !== "thinking" ? [] : [{ from, thinking: status, work } as Msg])];
  }
  const line = pendingLine(a);
  if (a.state === "desktop" && /^(Thinking|Carrying on)/.test(line)) return [{ from, thinking: line.replace(/…$/, "") }];
  const text = a.state === "failed" && a.interrupted && a.partial ? `${a.partial}\n\n${line}` : line;
  // One bubble, shown as Markdown (lists, tables, bold and links render; kit AgentMsg).
  const said: Msg = { from, say: [(a.state === "done" ? text : tx(text)).trim()].filter(Boolean) };
  const next: Msg[] = [];
  if (a.stopped && a.canContinue) next.push({ from, card: { k: "run", id, act: "continue" } });
  // Their own Claude account said something about its usage (extra usage, credits, its limit): the plain card.
  else if (a.usage) next.push({ from, card: { k: "claude-usage", why: a.usage, by: answeredInstead(a) } });
  else if (a.state === "failed" && (a.failKind === "account" || a.failKind === "limit")) next.push({ from, card: { k: "ai-fix", why: a.failKind } });
  else if (a.state === "failed") next.push({ from, card: { k: "suggest", items: [a.ask], again: true } });
  if (a.budgetStop) next.unshift({ from, card: { k: "budget" } });
  // A tool the team added wants to change something: its Approve card under the answer.
  if (a.noted?.length) next.unshift({ from, card: { k: "noted", notes: a.noted } });
  // The Chief's plan card and its question before it: only a question nothing was said after can be tapped.
  if (a.plan) next.unshift({ from, card: { k: "plan", plan: a.plan } });
  if (a.question && !a.plan) next.unshift({ from, card: { k: "choices", q: a.question, open: latest } });
  const asks = [...(a.approve ? [a.approve] : []), ...(a.cards ?? [])].map((c): Msg => ({ from, card: { k: "tool-ask", a: c, from } }));
  return [...stepMsg, said, ...asks, ...next];
}

/** Kept sends (the outbox) as the thread shows them: the question, then Thinking until the server has it, then its
 *  answer by its job; Not sent with Retry (the same send id) and Discard. A Continue shows no question of its own. */
function pendingMsgs(list: Pending[], agent: AgentKey): Msg[] {
  return list.flatMap((p): Msg[] => [
    ...(p.continueFrom ? [] : [{ you: p.text } as Msg]),
    p.state === "sent" && p.job ? ({ from: agent, ask: p.job } as Msg)
      : p.state === "failed" ? ({ from: agent, card: { k: "not-sent", text: p.text, reason: p.reason || undefined, onRetry: () => resendPending(p), onDiscard: () => dropPending(p.key) } } as Msg)
      : ({ from: agent, thinking: p.state === "uploading" ? t("Uploading…") : t("Thinking") } as Msg),
  ]);
}

/** A saved chat's messages as the thread shows them: a question still open shows its live state (by its job). */
function fromRows(rows: ChatMsgRow[], agent: AgentKey): Msg[] {
  return rows.flatMap((r): Msg[] => {
    if (r.role === "user") {
      const you = { you: r.text } as Msg;
      // Still going, stopped or interrupted: its live state by its job (streamed text, Stop, Continue, Try again).
      if (r.job && (r.state === "thinking" || r.state === "failed")) return [you, { from: agent, ask: r.job } as Msg];
      if (r.state === "failed") return [you, { from: agent, say: [tx(r.error ?? msg("It stopped"))] } as Msg];
      return [you];
    }
    // An answer whose job still waits on the person (Approve, or Continue after a Stop), kept facts, or the steps it
    // showed in this visit: shown by its job, so the card comes back after a reload, and an answer this window watched
    // looks the same when the chat catches up with the server.
    if (r.job && (r.approve || r.cards?.length || r.plan || r.question || (r.stopped && r.canContinue) || r.noted?.length || r.usage || r.budgetStop || keptSteps(r.job).length || wasWatched(r.job))) return [{ from: agent, ask: r.job } as Msg];
    // A plan's skipped run: the line, then its card with the choices.
    if (r.skip) return [...(r.text.trim() ? [{ from: agent, say: [r.text.trim()] } as Msg] : []), { from: agent, card: { k: "skip", s: r.skip } } as Msg];
    return r.text.trim() ? [{ from: agent, say: [r.text.trim()] } as Msg] : [];
  });
}

/** A saved chat's messages for a screen with its own message shapes (ABM, Outbound, the media agents): the words,
 *  and each answer still going or waiting on the person as its job (`job`, with what was saved of it), so Stop,
 *  Approve and Continue come back when the screen is left and opened again. */
export type SavedLine = ({ you: string } | { say: string } | { job: string; saved?: ChiefAsk }) & { /** The saved message it came from. */ seq?: number; at?: string };
export function savedLines(rows: ChatMsgRow[], agent: AgentKey): SavedLine[] {
  const asks = savedAsks(rows, agent);
  return rows.flatMap((r) => fromRows([r], agent).flatMap((m): SavedLine[] => {
    const from = { seq: r.seq, at: r.at };
    if ("you" in m) return [{ you: m.you, ...from }];
    if ("ask" in m && m.ask) return [{ job: m.ask, saved: asks.get(m.ask), ...from }];
    const say = "say" in m ? m.say : undefined;
    const text = Array.isArray(say) ? say.join("\n\n") : say ?? "";
    return text.trim() ? [{ say: text, ...from }] : [];
  }));
}

/** Saved answers, as asks: what the chat shows when the live list doesn't have that job (an older one). */
function savedAsks(rows: ChatMsgRow[], agent: AgentKey): Map<string, ChiefAsk> {
  return new Map(rows.filter((r) => r.role === "assistant" && r.job)
    .map((r): [string, ChiefAsk] => [r.job!, { id: r.job!, agent, ask: "", via: "server", state: "done", text: r.text, at: r.at, approve: r.approve, cards: r.cards, stopped: r.stopped, canContinue: r.canContinue, plan: r.plan, question: r.question, noted: r.noted, budgetStop: r.budgetStop, usage: r.usage, by: r.by }]));
}

/** A reopened chat's saved messages: the newest page, then earlier pages on "Load earlier". Read once when the chat
 *  opens; what's said after that is the live thread below. Kept for one chat of one company and person: another chat, company or person starts empty at once, and an answer for an earlier one (a slow load of
 *  chat A arriving after B opened) is dropped, so a chat never shows another's messages or a failed load the last. */
export function useSavedHistory(chatId: string, on: boolean, o: { agent: string; /** An existing chat (not New chat): its load shows a skeleton and a failure says so. */ reopened: boolean }) {
  const ident = `${chatOwner()}|${chatId}|${on ? 1 : 0}`;
  const current = useRef(ident); current.current = ident;
  const first = (on && o.reopened ? "loading" : "idle") as "idle" | "loading" | "failed";
  const [st, setSt] = useState<{ ident: string; rows: ChatMsgRow[]; next: number | null; state: "idle" | "loading" | "failed"; read: boolean }>(() => ({ ident, rows: [], next: null, state: first, read: false }));
  // What's kept for another chat isn't this chat's: nothing yet, loading.
  const mine = st.ident === ident ? st : { ident, rows: [] as ChatMsgRow[], next: null, state: first, read: false };
  const load = (before?: number) => {
    const asked = ident;
    setSt((p) => (p.ident === asked ? { ...p, state: "loading" } : { ident: asked, rows: [], next: null, state: "loading", read: false }));
    adapter.view("chief.chat", before ? { chatId, before } : { chatId }).then(
      (v) => { if (current.current !== asked) return; setSt((p) => ({ ident: asked, rows: [...v.rows, ...(before && p.ident === asked ? p.rows : [])], next: typeof v.nextCursor === "number" ? v.nextCursor : null, state: "idle", read: true })); },
      () => { if (current.current !== asked) return; setSt((p) => (p.ident === asked ? { ...p, state: o.reopened || p.read ? "failed" : "idle" } : { ident: asked, rows: [], next: null, state: o.reopened ? "failed" : "idle", read: false })); },
    );
  };
  // Catching up: the newest page read again, quietly, merged by seq into what's shown (the
  // server's copy wins; earlier pages loaded stay). A failed catch-up keeps what's on screen.
  const busy = useRef(false);
  const refresh = () => {
    const asked = ident;
    if (!on || busy.current) return;
    busy.current = true;
    adapter.view("chief.chat", { chatId }).then(
      (v) => { if (current.current !== asked) return; const pageNext = typeof v.nextCursor === "number" ? v.nextCursor : null; setSt((p) => { if (p.ident !== asked) return { ident: asked, rows: v.rows, next: pageNext, state: "idle", read: true }; const m = mergeRows(p.rows, v.rows, p.next, pageNext); return { ident: asked, rows: m.rows, next: m.next, state: p.state === "failed" ? "idle" : p.state, read: true }; }); },
      () => {},
    ).finally(() => { busy.current = false; });
  };
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => { if (on) load(); else setSt({ ident, rows: [], next: null, state: "idle", read: false }); }, [ident]);
  useChatSync(o.agent, chatId, on, refresh);
  return { rows: mine.rows, more: mine.next !== null, state: mine.state, earlier: () => { if (mine.next !== null) load(mine.next); }, retry: () => load(), refresh };
}

/** A reopened chat's older pages, for every agent's chat that shows saved messages (ABM, Outbound
 *  and the media agents showed only the newest page, with no way to the rest). */
export function LoadEarlier({ saved }: { saved: ReturnType<typeof useSavedHistory> }) {
  return <>
    {saved.more && <div data-earlier="" className="flex justify-center"><Primary label={t("Load earlier")} variant="ghost" busy={saved.state === "loading"} disabled={saved.state === "loading"} onClick={saved.earlier} /></div>}
    {saved.state === "failed" && <LoadFailed what={t("this chat")} onRetry={saved.retry} />}
  </>;
}

export function FrameChat({ agent, chatId, reopened = false, scene, greeting, empty }: { agent: AgentKey; /** The chat's id: the server keeps every message under it. */ chatId: string; /** An existing chat: load its saved messages. */ reopened?: boolean; scene?: Scene; greeting: Msg[]; /** A new chat: shown centred until the first message. */ empty?: { title: string; line?: string; faces?: AgentDef[] } }) {
  const [mine, setTyped] = useState<Msg[]>([]);
  // Every chat of a real company reads its saved messages and catches up with the server: what
  // this window said that the server now has shows once, from the server; a send on its way or Not sent stays.
  const saved = useSavedHistory(chatId, isLive("frame.session"), { agent, reopened });
  const jobs = savedJobs(saved.rows);
  // Sends this screen shows itself (claimed); sends of this chat it doesn't (a reload or restart while they waited, or
  // the screen was left) come from the outbox after what's said here, until the saved messages have them.
  const claim = useSendClaims(`${chatOwner()}|${chatId}`);
  const restored = pendingMsgs(useOutbox(agent, chatId, isLive("frame.session"), jobs), agent);
  const typed = [...withoutSaved(mine, (m) => ("ask" in m && m.ask && m.ask !== FALLBACK ? m.ask : undefined), (m) => "you" in m, jobs), ...restored];
  const [input, setInput] = useDraft(agent); // kept per agent while you visit others
  const scroller = useRef<HTMLDivElement>(null);
  useKeptScroll(`chat:${agent}`, scroller);
  const { openArtifact } = useFrame();
  const liveAsks = useAsks(chatId);
  // The live list first; a saved answer's card (an older job the list no longer has) fills in.
  const asks = new Map([...savedAsks(saved.rows, agent), ...liveAsks]);
  // An AI ask shows its answer when it has one (live channel), else where it is ("Thinking…", "Paused: open the Mac app").
  const saw = [...typed, ...fromRows(saved.rows, agent)];
  const now = useNow(pendingAsks(saw, asks));
  // The answer still going: its events (text as it arrives, the step, a retry) every second while it runs.
  const runningId = [...saw].reverse().map((m) => ("ask" in m ? m.ask : undefined)).find((x) => x && x !== FALLBACK && asks.get(x)?.state === "thinking");
  const live = useLive(runningId, !!runningId);
  // The answer watched last: its words flow in evenly, the end of them too once it has finished.
  const watched = useRef<string>(undefined); if (runningId) watched.current = runningId;
  // An answer that streamed in shows whole when it's done (no typing it out again).
  const streamed = useRef(""); const cameIn = live.text.trim() || (watched.current && asks.get(watched.current)?.state === "done" ? pendingLine(asks.get(watched.current)!) : "");
  if (cameIn) streamed.current = cameIn.replace(/\*\*/g, "").replace(/\s+/g, " ").trim().slice(0, 40);
  const wasStreamed = (say: string[]) => !!streamed.current && say.join(" ").replace(/\*\*/g, "").replace(/\s+/g, " ").trim().startsWith(streamed.current);
  const seenAsk = watched.current ? asks.get(watched.current) : undefined;
  const over = !!seenAsk && seenAsk.state === "done";
  const flow = useReveal(watched.current, over ? pendingLine(seenAsk) : live.text, over);
  const shownLive = { ...live, text: flow.text, busy: over && flow.busy };
  // The Chief's question can be tapped until the person says something after it, however many days later: lines the app
  // adds meanwhile (a step done, a run skipped) don't close it.
  const all = [...fromRows(saved.rows, agent), ...typed];
  const unanswered = all.slice(all.findLastIndex((m) => "you" in m) + 1);
  const newestAsk = unanswered.map((m) => ("ask" in m ? m.ask : undefined)).findLast((x) => x && asks.get(x)?.question);
  const shownAsk = (m: Msg) => ("ask" in m && m.ask ? askShown(m.from ?? agent, asks.get(m.ask), now, m.ask, m.ask === runningId || (m.ask === watched.current && shownLive.busy) ? shownLive : undefined, m.ask === newestAsk) : []);
  // The "Open …" chip that goes with an answer waits for it: never under "Thinking".
  const stillThinking = (m?: Msg) => !!m && "ask" in m && !!m.ask && m.ask !== FALLBACK && shownAsk(m).some((x) => "thinking" in x && !!x.thinking);
  const show = (list: Msg[]) => list.flatMap((m, i): Msg[] => ("ask" in m && m.ask && m.ask !== FALLBACK ? shownAsk(m)
    : !("you" in m) && m.card?.k === "suggest" && !m.say && stillThinking(list[i - 1]) ? [] : [m]));
  const answered = show(typed);
  // A reopened chat: its saved messages first, then today's opening below them, then what's said now.
  const history = show(fromRows(saved.rows, agent));
  // The opening (a greeting, a line about what needs you) is for a NEW chat only, never added into a conversation
  //: a reopened chat, its saved messages still loading or there, has none.
  const opener = reopened && isLive("frame.session") && (history.length > 0 || saved.state === "loading") ? []
    : openingLeft(greeting, history);
  const msgs = [...opener, ...history, ...(scene?.msgs ?? []), ...answered];
  // Only the newest reply that arrived while you watch types itself out; the opening and history show at once.
  const opening = runs([...opener, ...history, ...(scene?.msgs ?? [])]).length;
  const typedOut = useRef(new Set<string>());
  const [, typedTick] = useState(0);
  const waited = useRef(new Set<number>());   // runs that showed Thinking first: their answer skips the dots
  const inbox = useAgentInbox(agent, () => scroller.current?.scrollTo({ top: scroller.current.scrollHeight }));
  // A message an agent sends while the chat is open stays where the thread was when it came: turns after it go below.
  const place = useArrivalSlots(inbox.arrivals);
  useFollow(scroller, typed.length, chatId);
  // Flows started from the Flows panel or Work.
  const addRef = useRef(setTyped); addRef.current = setTyped;
  useEffect(() => {
    const f = (e: Event) => { const fl = flowById((e as CustomEvent<string>).detail); if (fl && CHIEF_PLANS.has(fl.id) && agent === "chief") sendRef.current(tx(fl.ask)); else if (fl) addRef.current((p) => [...p, { you: fl.ask }, ...flowMsgs(fl, agent)]); };
    window.addEventListener("agent-frame:flow", f); return () => window.removeEventListener("agent-frame:flow", f);
  }, [agent]);
  // Continue a stopped answer: its AI session carries on from where it stopped.
  const contRef = useRef<(id: string) => void>(() => {});
  useEffect(() => { const f = (e: Event) => contRef.current((e as CustomEvent<string>).detail); window.addEventListener("agent-frame:continue", f); return () => window.removeEventListener("agent-frame:continue", f); }, []);
  contRef.current = (id: string) => {
    const wait: Msg = { from: agent, thinking: t("Thinking") };
    setTyped((p) => [...p, wait]);
    const key = newSendKey(); claim(key);
    void askAi(agent, msg("Continue"), turnsOf(msgs), chatId, key, { continueFrom: id })
      .then((nid) => setTyped((p) => p.map((m) => (m === wait ? (nid ? { from: agent, ask: nid } as Msg : { from: agent, say: t("I couldn't send that. Check your connection and ask again.") } as Msg) : m))))
      .catch((e: Error) => setTyped((p) => p.map((m) => (m === wait ? { from: agent, say: e?.message || t("I couldn't send that. Check your connection and ask again.") } as Msg : m))));
  };
  // A quiet suggestion in a fresh chat asks it.
  const sendRef = useRef<(t: string, att?: Attached[], how?: How) => void>(() => {});
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const failedKeys = useRef(new Map<string, string>());
  // A tap on the Chief's question (plan-card.tsx): said as if typed, so it goes to the AI.
  useEffect(() => { const f = (e: Event) => sendRef.current((e as CustomEvent<string>).detail); window.addEventListener("agent-frame:answer", f); return () => window.removeEventListener("agent-frame:answer", f); }, []);
  // A chip clicked on screen ("agent-frame:ask"): its exact shortcut, else the AI.
  useEffect(() => { const f = (e: Event) => sendRef.current((e as CustomEvent<string>).detail, [], "chip"); window.addEventListener("agent-frame:ask", f); return () => window.removeEventListener("agent-frame:ask", f); }, []);
  // Arrived from the Flows library on another page (?run=<flow>): start it here.
  useEffect(() => {
    const run = new URLSearchParams(window.location.search).get("run"); if (!run) return;
    const fl = flowById(`${agent}.${run}`) ?? flowById(run);
    // The Chief's ready-made plans are asked: the Chief's own AI asks its questions and shows the plan.
    if (fl && CHIEF_PLANS.has(fl.id) && agent === "chief") { const u = new URL(window.location.href); u.searchParams.delete("run"); window.history.replaceState(window.history.state, "", u.pathname + u.search + u.hash); sendRef.current(tx(fl.ask)); return; }
    if (fl) setTyped((p) => [...p, { you: fl.ask }, ...flowMsgs(fl, agent)]);
  }, [agent]);
  // Asked from the Mac menu bar panel (suggestions-panel.tsx; ?ask=… on a fresh load): sent once, then taken off the address.
  useEffect(() => {
    const u = new URL(window.location.href); const inUrl = u.searchParams.get("ask")?.trim();
    if (inUrl) { u.searchParams.delete("ask"); window.history.replaceState(window.history.state, "", u.pathname + u.search + u.hash); }
    const ask = takeAsk(agent) ?? inUrl; if (ask) sendRef.current(ask);
  }, [agent]);
  const send = (raw: string, att: Attached[] = [], how: How = "typed") => {
    const translationValue = raw.trim(); if (!translationValue && !att.length) return; if (how === "typed") setInput("");
    // A real company's files: sent to the app first, then the question names them for the agent to read.
    if (att.length && isLive("frame.session")) {
      // Bound to this chat: this screen shows one chat; left meanwhile, the files' question
      // still goes to it (and shows there).
      const up: Msg = { from: agent, thinking: t("Uploading {names}…", { names: att.map((a) => a.name).join(", ") }) };
      setTyped((p) => [...p, up]);
      sendFilesTo({ claim, agent, chatId, text: raw, att, stillHere: () => mounted.current,
        here: (full) => { setTyped((p) => p.filter((m) => m !== up)); sendRef.current(full, [], how === "chip" ? "chip" : "file"); },
        failedHere: (e) => setTyped((p) => [...p.filter((m) => m !== up), { you: [translationValue, ...att.map((a) => t("Attached {name}", { name: a.name }))].filter(Boolean).join("\n") }, { from: agent, say: e.message }]) });
      return;
    }
    const files: Msg[] = att.length ? [{ you: t("Attached {files}", { files: att.map((a) => a.name).join(", ") }) }, { from: agent, say: tn(att.length, "Got it. I'll read it and keep what matters as facts you can check in Company.", "Got all {count}. I'll read them and keep what matters as facts you can check in Company.") }] : [];
    const routed = translationValue ? route(translationValue, agent, how) : [];
    const pending = routed.find((m) => "ask" in m && m.ask === FALLBACK);
    // The "Open …" chip goes with the AI's answer; without an AI, "Did you mean" already lists the screen.
    const chip = pending ? routed[routed.indexOf(pending) + 1] : undefined;
    // A real company's question shows Thinking at once; "Did you mean" only if no AI takes it (never a flash of it first).
    const waiting: Msg | undefined = pending && isLive("frame.session") ? { from: agent, thinking: t("Thinking") } : undefined;
    const reply = (chip ? routed.filter((m) => m !== chip) : routed).map((m) => (m === pending && waiting ? waiting : m));
    const slot = waiting ?? pending;
    setTyped((p) => [...p, ...files, ...reply]);
    // A question, or nothing on screen matched: the AI answers (their AI in the Mac app, else the company AI) where there is one.
    // One id per send: Retry after a failure sends the same id, so a send that did reach the server never runs twice.
    if (translationValue && pending) {
      const key = failedKeys.current.get(translationValue) ?? newSendKey();
      failedKeys.current.delete(translationValue);
      const said = routed.find((m) => "you" in m);
      keepChat(agent, chatId); // before it goes: this chat reopens after a reload, a restart, or leaving mid-send
      claim(key);
      void askAi(agent, translationValue, turnsOf(msgs), chatId, key).then((id) => {
        setTyped((p) => p.flatMap((m) => (m !== slot ? [m] : id ? [{ from: agent, ask: id } as Msg, ...(chip ? [chip] : [])] : [pending, ...(chip ? [chip] : [])])));
      }).catch((e: Error) => {
        // Not sent: the exact words stay, with Retry (same send id) and Discard; nothing is left saying Thinking.
        failedKeys.current.set(translationValue, key);
        const card: Msg = { from: agent, card: { k: "not-sent", text: translationValue, reason: e?.message,
          onRetry: () => { setTyped((p) => p.filter((m) => m !== card && m !== said)); sendRef.current(translationValue); },
          onDiscard: () => { failedKeys.current.delete(translationValue); dropPending(key); setTyped((p) => p.filter((m) => m !== card)); } } };
        setTyped((p) => p.flatMap((m) => (m === slot ? [card] : [m])));
      });
    }
  };
  sendRef.current = send;
  const runFlow = (id: string) => { const fl = flowById(id); if (fl) setTyped((p) => [...p, { you: fl.ask }, ...flowMsgs(fl, agent)]); };
  return (
    <>
      <div className="relative min-h-0 flex-1">
        <div ref={scroller} className="h-full overflow-x-hidden overflow-y-auto">
          {empty && msgs.length === 0 ? (
            <div className="flex min-h-full w-full flex-col"><EmptyChat agent={asDef(agent)} title={empty.title} line={empty.line} faces={empty.faces} /></div>
          ) : <div {...chatLog()} className="mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            {saved.more && <div data-earlier="" className="flex justify-center"><Primary label={t("Load earlier")} variant="ghost" busy={saved.state === "loading"} disabled={saved.state === "loading"} onClick={saved.earlier} /></div>}
            {saved.state === "failed" && <LoadFailed what={t("this chat")} onRetry={saved.retry} />}
            {reopened && saved.state === "loading" && !saved.rows.length && <Skeleton rows={2} />}
            <DayChip />
            {(() => { const all = runs(msgs); const draw = (r: Run, i: number, rs: Run[]) => "you" in r ? <UserMsg key={i} text={r.you} /> : r.work ? <Working key={i} status={tx(r.thinking!)} work={r.work} /> : r.hear ? <CardView key={i} c={r.hear} /> : (() => {
              const k = `${i}:${r.say.join("\n")}`;
              if (r.thinking) waited.current.add(i);
              if (i < opening || i !== rs.length - 1 || r.thinking || !r.say.length || typedOut.current.has(k) || wasStreamed(r.say)) return null;
              return <AgentMsg key={i} agent={asDef(r.from)} named={r.from !== agent} face={r.face} actions={false}><Typed text={r.say} noDots={waited.current.has(i)} onTick={() => scroller.current?.scrollTo({ top: scroller.current.scrollHeight })} onDone={() => { typedOut.current.add(k); typedTick((n) => n + 1); }} /></AgentMsg>;
            })() ?? (
              <AgentMsg key={i} agent={asDef(r.from)} named={r.from !== agent} face={r.thinking ? "thinking" : r.face} text={r.say} actions={r.say.length > 0 && afterYou(rs, i) && !(i >= rs.length - 2 && shownLive.busy) && !rs.slice(i + 1).some((x) => !("you" in x) && x.thinking)} thinking={r.thinking ? tx(r.thinking) : undefined}>
                {r.cards.length > 0 && r.cards.map((c, j) => <CardView key={j} c={c} />)}
              </AgentMsg>
            ); const { at, late } = place(all.length, opening);
              // One list: a turn keeps its place when the chat catches up with the server (moved to another list, its card was
              // built again, and a click or typed words at that moment were lost).
              return <>{all.map((r, i) => <Fragment key={`r${i}`}>{i === opening && inbox.history}{i >= opening && at(i)}{draw(r, i, all)}</Fragment>)}{opening >= all.length && inbox.history}{late}</>; })()}
          </div>}
        </div>
      </div>
      <Composer agent={agent} value={input} onChange={setInput} onSend={(att) => send(input, att)} onFlow={runFlow} onAdd={() => openArtifact("flows")} offline={scene?.offline} />
    </>
  );
}

function Composer({ value, onChange, onSend, offline }: { agent: AgentKey; value: string; onChange: (v: string) => void; onSend: (attached: Attached[]) => void; onFlow: (id: string) => void; onAdd: () => void; offline?: boolean }) {
  // Demo/gallery: ?attach=menu opens the attachment menu, ?attach=chip starts with a file attached.
  const demo = typeof window !== "undefined" ? new URLSearchParams(window.location.search).get("attach") : null;
  // A real company's chat takes files and spreadsheets: the agent reads them (agent-frame/attach.ts); pictures in the desktop app.
  return <PromptBar suggest value={value} onChange={onChange} onSend={onSend} offline={offline} noPicture={noPictures(isLive("frame.session"))} initialMenu={demo === "menu"}
    initialAttached={demo === "chip" ? [{ id: "demo", name: "Q4 board update.pdf", size: 412_000, kind: "file" }, { id: "demo2", name: "target-accounts.csv", size: 18_000, kind: "sheet" }] : []} />;
}
