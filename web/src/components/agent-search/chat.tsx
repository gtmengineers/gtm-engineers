"use client";
import { t, msg, tx, tn } from "@/lib/i18n";
import { useHandedAsk } from "@/components/agent-frame/suggestions-panel";
import { useAgentInbox, useArrivalSlots } from "@/components/agent-frame/inbox";

// The Search agent's chat. It greets with what changed and what needs you, then answers plain questions with
// cards that read and act on the real Search store. Cards open artifacts on the right. Writing and free-form answers
// run on the customer's own AI (Ask AI on live); this file never writes copy itself.
import { emptyFor } from "@/components/agent-frame/registry";
import { RiCalendarScheduleLine, RiFlowChart } from "@remixicon/react";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { ScrollFade, useScrollFade } from "@/components/agent-ui/foundations/scroll-fade/scroll-fade";
import { allIntents, chatLog, routeAsk } from "@/components/agent-ui/kit";
import { quickPattern } from "./patterns";
import { AgentMsg, Block, BlockLead, DayChip, EmptyChat, useViewPlaceholder, greetingLine, NeedsList, PromptBar, Status, UserMsg, useFrame, type AgentDef, useDraft, useKeptScroll } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { useMyEmail } from "./support";
import { isLive } from "@/lib/mode";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { useView as useDataView } from "@/lib/data/hooks";
import { isLive as isLiveData } from "@/lib/data/api";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { scoreOwnKeyword } from "@/lib/search-kit";
import { useVis } from "@/lib/use-vis";
import type { State } from "@/lib/types";
import { BRIEF_HOVER, BRIEF_PRICE, aiWaitLine, num, planBreakdown, reviewLine, plural, searchWork, stopButtons, titleOf, type WorkItem, kwLine } from "./model";
import { stopReason, stopTitle } from "@/lib/store/stops";
import { AddMoneyButton } from "./add-money";
import { DataTools } from "./data-tools";
import { useRunCharges } from "./run-sources";
import { ideaGroups, similarLine } from "./ideas";
import { track } from "@/lib/analytics";
import { FLOWS, FlowSteps, flowAt, flowOf, flowPage, type FlowId } from "./flows";
import { paceFrom, route, type AskAction, type Card } from "./intents";
import { missingByQuestion, pct, useSearchNumbers } from "./numbers";
import { PosMove, Primary, usePrice } from "./ui";
import { attach } from "./attach";
import { publishWord } from "./publish-setup";
import { BrandMark, EngineMark, SiteLogo, aiNameOf, publishMarkOf } from "./logos";
import { paceLabel } from "./page-model";
import { useAI } from "@/lib/ai-connections";
import { needsMeaning, outlineWaits } from "@/lib/page-review";
import { FirstCheck, PromptsPicker, RUNS_LINE } from "./prompts";
import { GSC_HOVER } from "./refresh-view";
import { demoCompetitorOnly } from "@/lib/demo-lazy";
const demoTopic = (k: string) => (isLive() ? "" : demoCompetitorOnly().find((g) => g.keyword === k)?.topic ?? "");
import { RunningDot } from "@/components/agent-ui/kit";
import { stageLabel } from "./page-model";
import { keywordKey } from "@/lib/keyword-title";

import { live } from "./live";
import { AskReply, slashCommand, WithShownJobs } from "@/components/agent-frame/ask-reply";
import { Primary as FramePrimary } from "@/components/agent-frame/ui";
import { keepChat, lastChat, OPEN_CHAT } from "@/components/agent-frame/past-chats";
import { useChatOwner } from "@/components/agent-frame/owner";
import { adapter } from "@/lib/data";
import { askAi, newChatId, newSendKey, turnsOf } from "@/components/agent-frame/ask";
import { CardView as FrameCard } from "@/components/agent-frame/cards";
import { savedLines } from "@/components/agent-frame/chat";
import { useChatSync } from "@/components/agent-frame/chat-sync";
import type { ChatMsgRow } from "@/contracts/frame";
import { money as usdText } from "@/lib/money";
export const SEARCH_AGENT: AgentDef = { id: "search", name: msg("Search & AI answers"), tint: "sky", preview: "", href: "/agent/search" };

/* ================================================================ the thread */

export type Msg = { id: string; role: "you" | "agent"; at: number; text?: string; card?: Card; /** The saved message on the server it shows (absent: only this browser has it). */ seq?: number };

const uid = () => Math.random().toString(36).slice(2, 10);
/** Messages this computer keeps of a chat (its newest), so a reload shows it at once. Only a copy: the whole chat is on
 *  the server, and Load earlier reads the rest (the copy's size was a limit on history). */
const KEEP = 200;

/** One Search chat on this computer: its messages (the server's, with the cards only this browser has: flows, a send
 *  on its way, Not sent), kept under the company's and the person's ids and the chat's id (it
 *  was the company's name and the person, one slot for every chat, so a same-named company or a second window showed
 *  another chat's cards). Which chat is open is kept apart (`keepChat`). New chat starts a new server chat; Past chats
 *  opens one with its own copy, then the server's messages. */
type Kept = { owner: string; chat: string; msgs: Msg[] };
const threadKey = (owner: string, chat: string) => `agent-search-thread:${owner}:${chat}`;
function readKept(owner: string, chat: string): Msg[] {
  try {
    const raw = JSON.parse(localStorage.getItem(threadKey(owner, chat)) ?? "null") as Kept | null;
    // Only this company's and person's copy of this chat; a card that says it's another chat's never comes in.
    if (!raw || raw.owner !== owner || raw.chat !== chat || !Array.isArray(raw.msgs)) return [];
    return raw.msgs.filter((m) => !(m.card?.kind === "ask" && m.card.chat && m.card.chat !== chat)).slice(-KEEP);
  } catch { return []; }
}
function writeKept(owner: string, chat: string, msgs: Msg[]) {
  if (!owner) return;
  try { localStorage.setItem(threadKey(owner, chat), JSON.stringify({ owner, chat, msgs: msgs.slice(-KEEP) } satisfies Kept)); } catch { /* private window */ }
}

export function useThread(company: string) {
  const owner = useChatOwner();
  // Who the copies belong to: the company's and the person's ids (the demo has no session: one demo slot).
  const scope = owner || (isLive() ? "" : `demo:${company}`);
  const [msgs, setMsgs] = useState<Msg[]>([]);
  const [chatId, setChatId] = useState(() => (typeof window !== "undefined" && lastChat("search")) || newChatId());
  // Which chat's copy is loaded, for whom: a flow asked for by ?run= waits for it (else the load replaces it).
  const [loadedKey, setLoadedKey] = useState("");
  // The chat's start is on screen (nothing earlier on the server), and Load earlier is reading.
  const [start, setStart] = useState(false);
  const [earlierBusy, setEarlierBusy] = useState(false);
  // Jobs the server's messages carry (read this visit): a Continue's answer shown under its answer goes from there once
  // the chat has it as its own turn.
  const [jobs, setJobs] = useState<ReadonlySet<string>>(() => new Set());
  const seen = (rows: ChatMsgRow[]) => { const add = rows.map((r) => r.job).filter((j): j is string => !!j); if (add.length) setJobs((p) => (add.every((j) => p.has(j)) ? p : new Set([...p, ...add]))); };
  const key = scope ? threadKey(scope, chatId) : "";
  const live = useRef({ msgs, chatId, scope }); live.current = { msgs, chatId, scope };
  // Signed in (or another company or person): their own kept chat, or a new one.
  useEffect(() => { if (scope) setChatId(lastChat("search") || newChatId()); }, [scope]);
  useEffect(() => {
    if (!key) return;
    setMsgs(readKept(scope, chatId)); setStart(false); setJobs(new Set()); setLoadedKey(key);
  }, [key]); // eslint-disable-line react-hooks/exhaustive-deps
  /** Saved under the chat they belong to (never the chat open now, if that changed meanwhile). */
  const commit = (chat: string, f: (cur: Msg[]) => Msg[]) => setMsgs((cur) => {
    if (live.current.chatId !== chat) return cur;
    const next = f(cur); if (next !== cur) writeKept(live.current.scope, chat, next); return next;
  });
  /** The chat on the server this thread is: kept for a reload or coming back (before a send goes, too). */
  const setChat = (id: string) => { setChatId(id); live.current.chatId = id; keepChat("search", id); };
  /** Catch the thread up with its chat on the server: the server's messages are the thread; what only this browser
   *  has (a send on its way, Not sent, flow cards) stays, in time order. Pages back until it meets what's shown, so a
   *  long gap is never skipped; earlier pages already shown stay. Saved here, so a reload shows it too. */
  const sync = (chat: string) => {
    if (!isLive()) return;
    const known = live.current.chatId === chat ? Math.max(0, ...live.current.msgs.map((m) => m.seq ?? 0)) : 0;
    void serverRows(chat, known).then(({ rows, next }) => {
      if (live.current.chatId !== chat) return;
      if (next === null) setStart(true);
      seen(rows);
      commit(chat, (cur) => { const out = reconcile(cur, rows, chat); return sameThread(cur, out) ? cur : out; });
    }, () => {});
  };
  /** Load earlier: the page before the oldest saved message shown. */
  const earlier = () => {
    const chat = live.current.chatId;
    const first = Math.min(...live.current.msgs.map((m) => m.seq ?? Infinity));
    if (!isLive() || earlierBusy) return;
    setEarlierBusy(true);
    void adapter.view("chief.chat", Number.isFinite(first) ? { chatId: chat, before: first } : { chatId: chat }).then((v) => {
      if (live.current.chatId !== chat) return;
      const rows = (v.rows ?? []) as ChatMsgRow[];
      if (typeof v.nextCursor !== "number") setStart(true);
      seen(rows);
      commit(chat, (cur) => {
        const have = new Set(cur.map((m) => m.seq).filter((x) => x !== undefined));
        const older = serverMsgs(rows, chat).filter((m) => m.seq !== undefined && !have.has(m.seq) && m.seq < first);
        return older.length ? [...older, ...cur] : cur;
      });
    }, () => {}).finally(() => setEarlierBusy(false));
  };
  // A chat picked in Past chats (openChat("search", id)): this browser's own copy of it when it has one (its cards
  // too), then the server's messages. Picking the chat already open catches it up (useChatSync).
  useEffect(() => {
    const on = (e: Event) => {
      const d = (e as CustomEvent<{ agent: string; id: string }>).detail;
      if (d?.agent !== "search" || !d.id || d.id === live.current.chatId) return;
      setChat(d.id);
    };
    window.addEventListener(OPEN_CHAT, on);
    return () => window.removeEventListener(OPEN_CHAT, on);
  }); // eslint-disable-line react-hooks/exhaustive-deps
  // This chat's copy, once loaded (a reload, coming back, another chat picked): caught up with the server at once.
  useEffect(() => { if (loadedKey && loadedKey === key && owner) sync(chatId); }, [loadedKey]); // eslint-disable-line react-hooks/exhaustive-deps
  // The window back in focus, the chat picked again in Past chats, or an ask changed on the server (another window).
  useChatSync("search", chatId, loadedKey === key && !!owner && isLive(), () => sync(live.current.chatId));
  const hasSaved = msgs.some((m) => m.seq !== undefined);
  return {
    msgs, chatId, jobs, ready: !!scope && !!company && loadedKey === key,
    /** This person's chat is open (a new company has no search profile yet: `ready` waits for it). */
    loaded: !!scope && loadedKey === key,
    /** Earlier messages are on the server (Load earlier). */
    more: isLive() && hasSaved && !start, earlier, earlierBusy,
    keep: () => keepChat("search", chatId),
    add: (...m: Omit<Msg, "id" | "at">[]) => commit(chatId, (cur) => [...cur, ...m.map((x) => ({ ...x, id: uid(), at: Date.now() }))]),
    patch: (id: string, card: Card) => commit(chatId, (cur) => (cur.some((x) => x.id === id) ? cur.map((x) => (x.id === id ? { ...x, card } : x)) : cur)),
    clear: () => { setMsgs([]); setStart(false); setJobs(new Set()); const id = newChatId(); setChatId(id); live.current.chatId = id; keepChat("search", null); },
  };
}
export type Thread = ReturnType<typeof useThread>;

/** A chat's saved messages on the server: the newest page, then earlier pages until they reach `known` (the newest
 *  seq already shown) or the chat's start. `next`: the cursor before the oldest read (null: the chat's start). */
async function serverRows(chatId: string, known: number): Promise<{ rows: ChatMsgRow[]; next: number | null }> {
  let rows: ChatMsgRow[] = [];
  let before: number | undefined;
  for (;;) {
    const v = await adapter.view("chief.chat", before ? { chatId, before } : { chatId });
    const page = (v.rows ?? []) as ChatMsgRow[];
    rows = [...page, ...rows];
    const next = typeof v.nextCursor === "number" ? v.nextCursor : null;
    if (next === null || !known || page.some((r) => r.seq <= known)) return { rows, next };
    before = next;
  }
}

/** The server's messages as the thread shows them, each with the seq it came from and its time (ids follow the seq,
 *  so a message keeps its place on screen across catch-ups). Each answer still going, stopped or waiting for a yes is
 *  its job's ask card, so its live words, Stop, Approve and Continue come back. */
function serverMsgs(rows: ChatMsgRow[], chatId: string): Msg[] {
  let q = "";
  return savedLines(rows, "search").map((l): Msg => {
    const at = l.at ? Date.parse(l.at) || 0 : 0, seq = l.seq;
    if ("you" in l) { q = l.you; return { id: `s${seq}`, seq, role: "you", at, text: l.you }; }
    if ("say" in l) return { id: `s${seq}t`, seq, role: "agent", at, text: l.say };
    return { id: `s${seq}j`, seq, role: "agent", at, card: { kind: "ask", q, chat: chatId, msg: l.job, pending: false, saved: l.saved } };
  });
}

/** The thread caught up with its chat on the server. The server's messages are authoritative:
 *  this browser's copy of a saved message the server sent again (by seq), an ask card whose job the server has (with
 *  the question said just before it), and a copy of the same words kept before messages carried their seq, all give
 *  way to the server's. Saved messages older than what the server sent this time (earlier pages) stay. What only this
 *  browser has stays where it was in time: a send still on its way, Not sent with Try again, flow and other cards the
 *  server never had; a card of another chat never stays. */
function reconcile(local: Msg[], rows: ChatMsgRow[], chatId: string): Msg[] {
  const server = serverMsgs(rows, chatId);
  const from = rows.length ? Math.min(...rows.map((r) => r.seq)) : Infinity;
  const jobs = new Set(rows.map((r) => r.job).filter((j): j is string => !!j));
  const drop = new Set<number>();
  local.forEach((m, i) => {
    if (m.card?.kind === "ask" && m.card.chat && m.card.chat !== chatId) { drop.add(i); return; }
    if (m.seq !== undefined) { if (m.seq >= from) drop.add(i); return; }
    if (m.card?.kind !== "ask" || !m.card.msg || !jobs.has(m.card.msg)) return;
    drop.add(i);
    for (let k = i - 1; k >= 0; k--) { if (drop.has(k)) continue; if (local[k]!.role === "you" && local[k]!.seq === undefined) drop.add(k); break; }
  });
  // Words kept without a seq (a copy from before) that the server has: once, from the server.
  const unmatched = server.filter((m) => !m.card).map((m) => `${m.role}:${m.text ?? ""}`);
  const kept = local.filter((m, i) => {
    if (drop.has(i)) return false;
    if (m.card || m.seq !== undefined) return true;
    const k = unmatched.indexOf(`${m.role}:${m.text ?? ""}`);
    if (k < 0) return true;
    unmatched.splice(k, 1); return false;
  });
  if (!server.length) return kept;
  // Earlier saved messages first; then each side keeps its own order (the server's is its seq), this browser's
  // messages going in by their time.
  const older = kept.filter((m) => m.seq !== undefined);
  const mine = kept.filter((m) => m.seq === undefined);
  const out: Msg[] = [...older];
  let s = 0;
  for (const m of mine) { while (s < server.length && server[s]!.at <= m.at) out.push(server[s++]!); out.push(m); }
  while (s < server.length) out.push(server[s++]!);
  return out;
}
const sameThread = (a: Msg[], b: Msg[]) => a.length === b.length && JSON.stringify(a) === JSON.stringify(b);

/* ================================================================ chat view */

export function SearchChat({ thread, firstName, empty }: { thread: Thread; firstName: string; /** A new chat: the kit's centred empty state until the first message. */ empty?: boolean }) {
  const viewPlaceholder = useViewPlaceholder("search");

  const s = useStore();
  const fade = useScrollFade();
  const scroller = useRef<HTMLDivElement>(null);
  useKeptScroll(`chat:${"search"}`, scroller);
  const inbox = useAgentInbox("search", () => scroller.current?.scrollTo({ top: scroller.current.scrollHeight }));
  const place = useArrivalSlots(inbox.arrivals);   // what an agent says while the chat is open stays in time order
  const [input, setInput] = useDraft("search"); // kept per agent while you visit others
  const { openArtifact, closeArtifact } = useFrame();
  useProgressFeed(thread);
  // Follow new messages.
  // Cards lay out after the message lands (and a returning chat loads from storage), so follow to the real bottom a
  // few times, and keep to the bottom while content grows if you were already there (QA2: stopped ~90 px short).
  const first = useRef(true), atEnd = useRef(true);
  useEffect(() => {
    const el = scroller.current; if (!el) return;
    // Reading further up: only their own new message brings them back down.
    if (!first.current && !atEnd.current && thread.msgs.at(-1)?.role !== "you" && thread.msgs.at(-2)?.role !== "you") return;
    atEnd.current = true;
    const go = (b: ScrollBehavior) => el.scrollTo({ top: el.scrollHeight, behavior: b });
    const how: ScrollBehavior = first.current ? "auto" : "smooth"; if (thread.msgs.length) first.current = false;
    go(how); const t = [setTimeout(() => go(how), 120), setTimeout(() => go(how), 450), setTimeout(() => go("auto"), 1200)]; // ui-timer: keep the thread scrolled to the end while cards grow
    return () => t.forEach(clearTimeout);
  }, [thread.msgs.at(-1)?.id]); // a new message at the end (earlier pages loading on top leave the scroll alone)
  useEffect(() => {
    const el = scroller.current; const inner = el?.firstElementChild; if (!el || !inner) return;
    const onScroll = () => { atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 140; };
    el.addEventListener("scroll", onScroll, { passive: true });
    const ro = new ResizeObserver(() => { if (atEnd.current) el.scrollTop = el.scrollHeight; }); ro.observe(inner);
    return () => { el.removeEventListener("scroll", onScroll); ro.disconnect(); };
  }, []);

  const send = (raw: string, how: "typed" | "chip" = "typed") => {
    const text = raw.trim(); if (!text) return; if (how === "typed") setInput("");
    // A real company: every typed message goes to Search's AI with its tools (the person's own Claude Code
    // in the Mac app), never lost or replaced by a screen. Only a click, or a slash command naming a flow ("/keyword
    // plan"), starts one.
    if (isLive()) {
      const cmd = how === "chip" ? text : slashCommand(text);
      const named = cmd === null ? undefined : FLOWS.find((f) => [f.name, f.ask].some((x) => x.toLowerCase().replace(/[^a-z ]/g, "") === cmd.toLowerCase().replace(/[^a-z ]/g, "").trim()));
      if (named) { startFlow(named.id, text); return; }
      thread.add({ role: "you", text }, { role: "agent", card: { kind: "ask", pending: true, q: text } });
      return;
    }
    // Typing a flow's name ("AI answers check", "keyword plan") starts that flow, same as the menu (QA2).
    const named = FLOWS.find((f) => [f.name, f.ask].some((x) => x.toLowerCase().replace(/[^a-z ]/g, "") === text.toLowerCase().replace(/[^a-z ]/g, "").trim()));
    if (named) { setInput(""); startFlow(named.id, text); return; }
    // Shared typed asks (pattern 8): "track X" / "add ai prompt: X" carry their words; a clear match to one of
    // Search's own views opens it ("export rankings to csv" is the tracked-keywords table, not Upload a plan).
    const qp = quickPattern(text);
    if (qp) { thread.add({ role: "you", text }, { role: "agent", text: qp.say }); openArtifact(qp.open); return; }
    const ask = routeAsk(text, "search");
    if (ask.hit?.agent === "search") { thread.add({ role: "you", text }, { role: "agent", text: t("Here's {value1}.", { value1: ask.hit.label.toLowerCase() }) }); (ask.hit.go as (said?: string) => void)(text); return; } // the words go along ("the brief for clause library")
    const quick = quickAnswer(text);
    if (quick) { thread.add({ role: "you", text }, { role: "agent", ...quick }); return; }
    const r = route(text);
    if (r) {
      // A request that starts a flow shows the flow (its steps follow along); questions get their answer card.
      const asFlow: Partial<Record<Card["kind"], FlowId>> = { write: "article", refresh: "refresh", import: "import", repurpose: "repurpose", competitors: "competitors", setup: "setup" };
      const fid = asFlow[r.card.kind];
      const card: Card = fid ? { kind: "flow", flow: fid, keyword: r.card.kind === "write" ? r.card.keyword : undefined } : r.card;
      thread.add({ role: "you", text }, { role: "agent", text: r.say || undefined, card }); return;
    }
    thread.add({ role: "you", text }, { role: "agent", text: t("Did you mean:"), card: { kind: "closest", ids: ask.closest.map((i) => i.id) } });
  };
  const sendRef = useRef(send); sendRef.current = send;
  useHandedAsk("search", thread.loaded, (x) => (isLive() ? thread.add({ role: "you", text: x }, { role: "agent", card: { kind: "ask", pending: true, q: x } }) : sendRef.current(x, "chip")));
  // A chip from an answer (Try again) asks again.
  useEffect(() => { const f = (e: Event) => sendRef.current((e as CustomEvent<string>).detail, "chip"); window.addEventListener("agent-frame:ask", f); return () => window.removeEventListener("agent-frame:ask", f); }, []);
  const startFlow = (id: FlowId, said?: string) => {
    track("search_flow_started", { flow: id, typed: !!said });   // named step, like onboarding's (lib/analytics: no text sent)
    const f = FLOWS.find((x) => x.id === id)!;
    thread.add({ role: "you", text: said ?? f.ask }, { role: "agent", text: f.intro || undefined, card: { kind: "flow", flow: id } });
    if (f.open && window.innerWidth >= 1024) openArtifact(f.open);
    else if (window.innerWidth < 1024) closeArtifact("flows");
  };
  const runFlow = (id: FlowId) => startFlow(id);
  // Run from the Flows artifact or Work.
  const flowRef = useRef(runFlow); flowRef.current = runFlow;
  useEffect(() => { const f = (e: Event) => flowRef.current((e as CustomEvent<FlowId>).detail); window.addEventListener("agent-search:flow", f); return () => window.removeEventListener("agent-search:flow", f); }, []);
  // Write an article seeded with a keyword (a brief from an AI answer): the flow card starts with it filled in.
  useEffect(() => { const f = (e: Event) => addRef.current({ role: "agent", text: t("Starting a brief from that AI answer's topic."), card: { kind: "flow", flow: "article", keyword: (e as CustomEvent<string>).detail } }); window.addEventListener("agent-search:write", f); return () => window.removeEventListener("agent-search:write", f); }, []);
  // The Flows library (sidebar store button): "agent:run-flow" on this page, ?run=<flow> when it came from another one.
  useEffect(() => {
    const f = (e: Event) => { const d = (e as CustomEvent<{ agent?: string; local?: string }>).detail; if (d?.agent === "search" && d.local && FLOWS.some((x) => x.id === d.local)) flowRef.current(d.local as FlowId); };
    window.addEventListener("agent:run-flow", f);
    return () => window.removeEventListener("agent:run-flow", f);
  }, []);
  // ?run=<flow> from another agent's Flows: run it once this company's thread is loaded.
  useEffect(() => {
    if (!thread.ready) return;
    const run = new URLSearchParams(window.location.search).get("run");
    if (run && FLOWS.some((x) => x.id === run)) { flowRef.current(run as FlowId); const u = new URL(window.location.href); u.searchParams.delete("run"); window.history.replaceState(null, "", u.pathname + u.search); }
  }, [thread.ready]);
  const addRef = useRef(thread.add); addRef.current = thread.add;
  // A page started inside a flow from the panel (a refresh): the latest card of that flow follows the page.
  const msgsRef = useRef(thread.msgs); msgsRef.current = thread.msgs;
  const patchRef = useRef(thread.patch); patchRef.current = thread.patch;
  useEffect(() => {
    const f = (e: Event) => {
      const { flow, id } = (e as CustomEvent<{ flow: FlowId; id: string }>).detail;
      const m = [...msgsRef.current].reverse().find((x) => x.card?.kind === "flow" && x.card.flow === flow && !x.card.pageId);
      if (m) patchRef.current(m.id, { kind: "flow", flow, pageId: id });
      else addRef.current({ role: "agent", text: undefined, card: { kind: "flow", flow, pageId: id } });
    };
    window.addEventListener("agent-search:flow-page", f); return () => window.removeEventListener("agent-search:flow-page", f);
  }, []);
  useEffect(() => { const f = () => addRef.current({ role: "agent", text: t("Reading your competitors. I'll list what they rank for that you don't."), card: { kind: "gaps" } }); window.addEventListener("agent-search:gaps", f); return () => window.removeEventListener("agent-search:gaps", f); }, []);

  return (
    <>
      {/* A view open from the header switcher hides the thread; the composer stays. */}
      <div data-thread className="relative min-h-0 flex-1">
        <div ref={scroller} onScroll={fade.onScroll} className="h-full overflow-x-hidden overflow-y-auto">
          {empty && !thread.msgs.length ? (
            <div className="flex min-h-full w-full flex-col items-center justify-center gap-5 px-3 py-6"><div className="flex"><EmptyChat agent={SEARCH_AGENT} {...emptyFor("search")} /></div><FirstSearch s={s} onAsk={send} /></div>
          ) : <div {...chatLog(t("Search chat"))} className="mx-auto flex min-h-full w-full max-w-[800px] flex-col justify-end gap-7 px-3 pt-4 pb-6">
            {thread.more && <div data-earlier="" className="flex justify-center"><FramePrimary label={t("Load earlier")} variant="ghost" busy={thread.earlierBusy} disabled={thread.earlierBusy} onClick={thread.earlier} /></div>}
            <DayChip />
            {/* The opening is for a new chat only. */}
            {(!thread.msgs.length || !liveCompany()) && <Greeting s={s} firstName={firstName} onAsk={send} onFlow={runFlow} fresh={!thread.msgs.length} />}
            {inbox.history}
            <WithShownJobs jobs={thread.jobs}>{(() => { const sl = place(thread.msgs.length); return <>{thread.msgs.map((m, i) => <Fragment key={m.id}>{sl.at(i)}{m.role === "you"
              ? <UserMsg text={m.text ?? ""} />
              : <div id={`msg-${m.id}`} className="scroll-mt-4"><AgentMsg agent={SEARCH_AGENT} text={m.text ? tx(m.text) : m.text}>{m.card && <CardView card={m.card} msgId={m.id} thread={thread} onAsk={send} onFlow={runFlow} />}</AgentMsg></div>}</Fragment>)}{sl.late}</>; })()}</WithShownJobs>
          </div>}
        </div>
        <ScrollFade progress={fade.progress} surfaceClassName="from-background-secondary-default" />
      </div>
      <PromptBar suggest value={input} onChange={setInput} placeholder={viewPlaceholder} onSend={() => send(input)} attachItems={[{ id: "plan", label: t("Upload a plan"), hint: t("A sheet, a document, a link or pasted text"), icon: RiCalendarScheduleLine, onSelect: () => openArtifact("upload") }]} onAttach={(a) => { if (a.file) openArtifact(attach(a.file)); }} />
    </>
  );
}


/* ================================================================ greeting */

/** Nothing planned yet: what a keyword plan gives and costs, with talking it through first. */
function FirstSearch({ s, onAsk }: { s: State; onAsk: (t: string) => void }) {
  const price = usePrice("search.plan");
  const me = useMyEmail();
  const plan = searchWork(s, me, act, isLive(), price).find((w) => w.id === "plan-first")?.primary;
  if (!plan) return null;
  return (
    <div data-first-search="" className="flex max-w-[520px] flex-col gap-3 rounded-[20px] bg-background-primary-default p-4 text-start">
      <p className="text-[14px] leading-5 text-text-primary">{t("Nothing is planned for search yet. I can look at your site and your competitors with you and say where I'd start.")}</p>
      <p className="text-[14px] leading-5 text-text-secondary">{t("When you want the numbers, a keyword plan shows what your buyers type into Google, how hard each one is to win, and which pages to write first.")}</p>
      <div className="flex flex-wrap items-center gap-2">
        <Primary label={t("Talk it through")} onClick={() => onAsk(t("Where should we start with search? Look at my site and tell me what you'd do first."))} />
        <Primary label={plan.label} price={plan.price} variant="secondary" onClick={plan.run} />
      </div>
    </div>
  );
}

function Greeting({ s, firstName, onAsk, onFlow, fresh }: { s: State; firstName: string; onAsk: (t: string) => void; onFlow: (id: FlowId) => void; fresh: boolean }) {
  const me = useMyEmail();
  const n = useSearchNumbers(s);
  const vis = useVis(s);
  const planPrice = usePrice("search.plan");
  const compPrice = usePrice("search.competitor_research", Math.max(1, s.competitors.filter((c) => c.on).length));
  const work = useMemo(() => searchWork(s, me, act, isLive(), planPrice, compPrice), [s, me, planPrice, compPrice]);
  // What it says, and which needs-you items it lists, are fixed the first time the numbers are in.
  const [frozen, setFrozen] = useState<{ lines: string[]; ids: string[]; setup: number } | null>(null);
  const session = useDataView("frame.session").data;
  useEffect(() => {
    if (frozen || !n.ready) return;
    if (isLiveData("frame.session") && !session?.summary) return;   // a real company: wait for who's signed in, so it greets them by name
    // Nothing planned yet isn't a job waiting on them: the opening offers it in words (below).
    const needs = work.filter((w) => w.group === "needs" && w.id !== "plan-first"); const running = work.filter((w) => w.group === "running");
    const lines: string[] = [];
    // Calm pass: one short sentence; the numbers live in Rankings and on the dashboard.
    // The kit's greeting (Chief/ABM/LinkedIn): time-of-day word and name, then the count, said once.
    const co = liveCompany(); const meFirst = (session?.summary as { me?: { first?: string } } | undefined)?.me?.first;   // a real company: its signed-in person, never the demo's Sarah
    lines.push(greetingLine(firstName || meFirst || co?.first || (isLive() || co ? "" : "Sarah"), needs.length));
    void pct; void num; void vis;
    const setup = setupLeft(s);
    // The needs card's own header says how many (said once); the sentence is only for when nothing does.
    // No "Nothing needs you" line in a chat: the greeting says a count only when something does.
    setFrozen({ lines, ids: needs.map((w) => w.id), setup });
  }, [n.ready, frozen, work, session]); // eslint-disable-line react-hooks/exhaustive-deps
  if (!frozen) return null;
  const needs = work.filter((w) => w.group === "needs" && frozen.ids.includes(w.id));
  const first = work.find((w) => w.id === "plan-first");
  return (
    <AgentMsg agent={SEARCH_AGENT} text={frozen.lines} actions={false}>
      {/* Setup steps that are asked when a job needs them don't need a card here (the bar: few cards); only a missing site does. */}
      {frozen.setup > 0 && !s.context?.site && !first && <SetupCard compact />}
      {needs.length > 0 && <NeedsBlock items={needs.slice(0, 3)} more={needs.length - 3} />}
      {first && <FirstSearch s={s} onAsk={onAsk} />}
      {/* Big jobs stay one click away: the suggestions above the chat box. */}
      {(
        <div className="flex flex-wrap gap-2">
          {/* A draft waiting for review is one click from home, not six. */}
          {(() => { const d = s.pages.find((p) => p.state === "review"); return d && !needs.slice(0, 3).some((n) => /draft/i.test(n.title)) ? <button type="button" onClick={() => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: `page:${d.id}` }))} className="inline-flex h-9 cursor-pointer items-center rounded-full bg-background-primary-default px-3 text-body-regular text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover hover:text-text-primary max-lg:h-11">{t("Review the draft")}</button> : null; })()}
        </div>
      )}
      {/* A fresh chat: at most 3 quiet text suggestions (calm pass: no pictures, no chip row). */}
      {fresh && !needs.length && !first && (
        <div className="flex flex-col items-start gap-1 ps-1">
          {(["keywords", "refresh", "ai"] as FlowId[]).map((id) => (
            <button key={id} type="button" onClick={() => onFlow(id)} className="-ms-2 min-h-10 cursor-pointer rounded-lg px-2 text-start text-body-regular text-text-secondary hover:bg-background-secondary-hover hover:text-text-primary">{flowOf(id).ask}</button>
          ))}
        </div>
      )}
    </AgentMsg>
  );
}

/** Setup steps still open, for the first visit (site, Search Console, your AI, where pages go). Pace always has a value. */
export function setupLeft(s: State): number {
  return [!!s.context?.site, s.connections.searchConsole, s.connections.claude, !!s.connections.publish].filter((x) => !x).length;
}

/** Things finishing or needing you while you're here: a new message at the bottom, with its card. */
export function useProgressFeed(thread: Thread) {
  const s = useStore();
  const ai = useAI().view;
  const prev = useRef<{ pages: Map<string, string>; versions: Map<string, number>; stops: Set<string>; comp?: string; discovery: string; claude: boolean; gsc: boolean } | null>(null);
  useEffect(() => {
    const key = (p: State["pages"][number]) => [p.state, outlineWaits(s, p) ? "o" : "", needsMeaning(p) ? "m" : "", p.publish?.merged ? "g" : ""].join("|");
    const now = { pages: new Map(s.pages.map((p) => [p.id, key(p)])), versions: new Map(s.pages.map((p) => [p.id, p.versions.length])), stops: new Set((s.stops ?? []).map((x) => x.id)),
      comp: s.compRead ? `${s.compRead.at}|${s.compRead.state}` : undefined, discovery: s.discovery, claude: s.connections.claude, gsc: s.connections.searchConsole };
    const was = prev.current; prev.current = now;
    if (!was) return;
    const say = (text: string, card?: Card) => thread.add({ role: "agent", text, card });
    // One card per page per conversation: when the page already has a card here (its flow or the page), the progress
    // line is text only and that card (which updates itself) scrolls into view; otherwise the line brings the card.
    const pageCard = (id: string): Card | undefined => {
      const had = thread.msgs.find((m) => (m.card?.kind === "flow" && m.card.pageId === id) || (m.card?.kind === "page" && m.card.id === id));
      if (!had) return { kind: "page", id };
      setTimeout(() => document.getElementById(`msg-${had.id}`)?.scrollIntoView({ behavior: "smooth", block: "nearest" }), 450); // ui-timer: scroll the card into view after it renders
      return undefined;
    };
    // Work that stopped: said here with its next step; the page's own progress line is left out then.
    const fresh = (s.stops ?? []).filter((x) => !was.stops.has(x.id) && !x.done);
    // The card says it all (title, reason, next step): no bubble repeating it.
    for (const st of fresh) thread.add({ role: "agent", card: { kind: "stop", id: st.id } });
    const stoppedPage = new Set(fresh.map((x) => x.ref));
    // Many pages moving at once (a big plan, a catch-up after a while away): one line and the Needs-you card, not a
    // flood of cards.
    const lines: [string, Card | undefined][] = [];
    const pageSay = (text: string, card?: Card) => lines.push([text, card]);
    for (const p of s.pages) {
      const before = was.pages.get(p.id); const k = now.pages.get(p.id);
      if (!before || before === k || stoppedPage.has(p.id)) continue;
      const textValue = titleOf(p);
      const grew = (now.versions.get(p.id) ?? 0) > (was.versions.get(p.id) ?? 0);
      const revising = before.startsWith("changes") || (was.versions.get(p.id) ?? 0) > 0;
      if (needsMeaning(p) && !before.includes("|m|")) pageSay(t("“{value1}” can mean two things. Pick which before anything is written.", { value1: p.keyword }), pageCard(p.id));
      else if (outlineWaits(s, p) && !before.includes("|o|")) pageSay(t("The brief for “{textValue}” is ready. Change the outline if you like, then approve it.", { textValue }), pageCard(p.id));
      // M2: a revision waiting on the AI isn't "the brief is approved".
      else if (p.state === "waiting_claude" && !before.startsWith("waiting_claude")) pageSay(aiWaitLine(textValue, revising), pageCard(p.id));
      // B3: back in review with no new version is not "the draft is ready".
      else if (p.state === "review" && !before.startsWith("review")) pageSay(reviewLine(textValue, p.versions.length, grew, before.startsWith("changes")), pageCard(p.id));
      else if (p.state === "pr" && !before.startsWith("pr")) pageSay(t("The pull request for “{textValue}” is open. It goes live once it's merged.", { textValue }), pageCard(p.id));
      else if (p.state === "published" && !before.startsWith("published")) pageSay(t("“{textValue}” is live. The first ranking check runs on Monday.", { textValue }), pageCard(p.id));
    }
    if (lines.length > 3) say(tn(lines.length, "{count} page moved on. Here's what needs you now.", "{count} pages moved on. Here's what needs you now."), { kind: "needs" });
    else for (const [text, card] of lines) say(text, card);
    if (was.discovery === "running" && s.discovery === "done") {
      // The same count the card under it uses ("8 ideas" over a card of 5).
      const n = ideaGroups(s, act).ideas.length;
      say(n > 5 ? tn(n, "{value1}: {count} idea to write next. The top 5 by traffic you can win:", "{value1}: {count} ideas to write next. The top 5 by traffic you can win:", { value1: isLive() ? "Your keyword plan is ready" : "Your keyword plan is ready (demo)" }) : tn(n, "{value1}: {count} idea to write next.", "{value1}: {count} ideas to write next.", { value1: isLive() ? "Your keyword plan is ready" : "Your keyword plan is ready (demo)" }), { kind: "ideas" });
    }
    if (!was.claude && s.connections.claude) {
      const which = ai?.writer === "chatgpt" ? "ChatGPT" : ai?.writer === "key" ? t("your API key") : ai?.writer === "claude" ? "Claude" : isLive() ? t("your AI") : t("Claude (demo)");
      say(t("Connected {which}. Your pages are written on it, on your own plan.", { which }));
    }
    if (!was.gsc && s.connections.searchConsole) say(t("Search Console is connected. Clicks, impressions and CTR now come from it."), { kind: "rankings" });
    // Live competitor read finished: only now are they read, and the gaps come with it.
    if (now.comp !== was.comp && s.compRead?.state === "done" && isLive()) say(tn(s.compRead.domains.length, "Read {count} competitor. Here's what they rank for that you don't.", "Read {count} competitors. Here's what they rank for that you don't."), { kind: "gaps" });
  }, [s]); // eslint-disable-line react-hooks/exhaustive-deps
}

function MovesTable({ moves }: { moves: { keyword: string; pos: number; delta: number; volume?: number }[] }) {
  return (
    <div className="flex flex-col divide-y divide-separator-border">
      {moves.map((m) => (
        <div key={m.keyword} className="flex min-h-10 items-center gap-3 px-3 py-1.5">
          <span className="min-w-0 flex-1 truncate text-body-regular text-text-primary" title={m.keyword}>{m.keyword}</span>
          {m.volume ? <span className="hidden w-20 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums sm:inline" title={t("Searches a month")}>{num(m.volume)} SV</span> : null}
          <span className="w-10 shrink-0 text-end text-body-medium text-text-primary tabular-nums" title={t("Position")}>#{m.pos}</span>
          <span className="w-20 shrink-0 text-end"><PosMove places={m.delta} /></span>
        </div>
      ))}
    </div>
  );
}

/** Needs you: the kit's NeedsList (Chief/ABM/LinkedIn): no title, at most 3 rows of title + ONE button (secondary actions
 *  such as Skip live inside the item), "N more in Work" as the quiet link under it. */
export function NeedsBlock({ items, more = 0 }: { items: WorkItem[]; more?: number }) {
  const { openArtifact } = useFrame();
  const open = (w: WorkItem) => (w.open ? openArtifact(w.open) : w.href ? window.location.assign(w.href) : openArtifact("work"));
  return (
    <NeedsList more={Math.max(0, more)} onMore={() => openArtifact("work")}
      rows={items.map((w) => ({ id: w.id, title: w.title, button: { label: w.primary?.label ?? t("Open"), price: w.primary?.price, onClick: w.primary?.href ? () => window.location.assign(w.primary!.href!) : w.primary?.run ?? (() => open(w)) } }))} />
  );
}

/** A work item's buttons. `quiet`: not the card's first item, so its main button is secondary (one primary per card). */
export function WorkButtons({ w, onOpen, quiet = false }: { w: WorkItem; onOpen: () => void; quiet?: boolean }) {
  const p = w.primary;
  return (
    <div className="flex shrink-0 flex-col gap-2 sm:flex-row sm:items-center">
      {p ? <Primary label={tx(p.label)} price={p.price} href={p.href} variant={quiet ? "secondary" : "primary"} onClick={p.run ?? onOpen} /> : <Primary label={t("Open")} variant="secondary" onClick={onOpen} />}
      {w.secondary && <Primary label={tx(w.secondary.label)} price={w.secondary.price} variant={w.secondary.href || w.secondary.price ? "secondary" : "ghost"} href={w.secondary.href} onClick={w.secondary.run} />}
    </div>
  );
}

/* ================================================================ cards */

function CardView({ card, msgId, thread, onAsk, onFlow }: { card: Card; msgId: string; thread: Thread; onAsk: (t: string) => void; onFlow: (id: FlowId) => void }) {
  switch (card.kind) {
    case "needs": return <NeedsCard />;
    case "ideas": return <IdeasCard thread={thread} />;
    case "keywords": return <IdeasCard thread={thread} />;
    case "write": return <WriteCard keyword={card.keyword} thread={thread} msgId={msgId} />;
    case "page": return <PageCard id={card.id} />;
    case "rankings": return <RankingsCard q={card.q} />;
    case "ai": return <AiCard thread={thread} q={card.q} />;
    case "plan": return <PlanCard />;
    case "setup": return <SetupCard />;
    case "competitors": return <CompetitorsCard thread={thread} />;
    case "repurpose": return <RepurposeCard />;
    case "import": return <SimpleOpen tag={t("Bring in")} title={t("Bring in an article")} line={t("Paste it, upload .docx/.md/.html, or a link. It opens in the editor with the Content Score; you review it like any draft.")} open="import" primary={t("Bring in an article")} />;
    case "refresh": return <RefreshCard />;
    case "help": return <HelpCard onFlow={onFlow} q={card.for} />;
    case "closest": return <ClosestCard ids={card.ids} />;
    case "spend": return <SpendCard />;
    case "pause": return <PauseCard on={card.on} msgId={msgId} thread={thread} done={card.done} />;
    case "pace": return <PaceCard n={card.n} msgId={msgId} thread={thread} done={card.done} />;
    case "upload": return <UploadCard thread={thread} />;
    case "gaps": return <GapsCard card={card} msgId={msgId} thread={thread} />;
    case "stop": return <StopCard id={card.id} />;
    case "flow": return <FlowCard flow={card.flow} thread={thread} onAsk={onAsk} msgId={msgId} pageId={card.pageId} keyword={card.keyword} />;
    case "ask": return <AskCard card={card} msgId={msgId} thread={thread} />;
  }
}

/** A job that stopped: what, why, and its one next step (Add money and Try again, Connect your AI, Try
 *  again with its price). Once it's running again or dismissed, the card says so and its buttons go. */
function StopCard({ id }: { id: string }) {
  const s = useStore(); const { openArtifact } = useFrame();
  const planPrice = usePrice("search.plan");
  const compPrice = usePrice("search.competitor_research", Math.max(1, s.competitors.filter((c) => c.on).length));
  const st = (s.stops ?? []).find((x) => x.id === id);
  if (!st) return null;
  const b = stopButtons(s, st, act, isLive(), { plan: planPrice, competitors: compPrice });
  const run = (x: NonNullable<WorkItem["primary"]>) => (x.run ? x.run() : x.href ? window.open(x.href, "_blank") : b.open ? openArtifact(b.open) : b.href ? window.location.assign(b.href) : undefined);
  return (
    <Block tag={t("Stopped")} title={stopTitle(s, st)} open={b.open}
      footer={st.done ? undefined : <>
        <Primary label={tx(b.primary.label)} price={b.primary.price} href={b.primary.href} onClick={b.primary.href ? undefined : () => run(b.primary)} />
        {b.secondary && <Primary label={tx(b.secondary.label)} price={b.secondary.price} variant="secondary" href={b.secondary.href} onClick={b.secondary.href ? undefined : () => run(b.secondary!)} />}
        <Primary label={t("Dismiss")} variant="ghost" onClick={() => act.dismissStop(st.id)} />
      </>}>
      <p className="text-body-regular text-text-secondary">{st.done ? t("Done or dismissed. Nothing more to do here.") : stopReason(st.text)}</p>
    </Block>
  );
}

function NeedsCard() {
  const s = useStore(); const me = useMyEmail();
  const planPrice = usePrice("search.plan");
  const compPrice = usePrice("search.competitor_research", Math.max(1, s.competitors.filter((c) => c.on).length));
  const needs = searchWork(s, me, act, isLive(), planPrice, compPrice).filter((w) => w.group === "needs");
  if (!needs.length) return <Block tag={t("Work")} title={t("Nothing needs you")} open="work"><p className="text-body-regular text-text-secondary">{t("Everything running is on its way. Work shows what's running, waiting and scheduled.")}</p></Block>;
  return <NeedsBlock items={needs.slice(0, 3)} more={needs.length - 3} />;
}

/** Write next: the best ideas from the keyword plan, each with Write brief (price) and Add to plan. */
function IdeasCard({ thread }: { thread: Thread }) {
  const s = useStore();
  const planPrice = usePrice("search.plan");
  // Regrouped like Recommendations (main): one row per page, +N similar, Plan takes the group.
  const g = ideaGroups(s, act);
  const ideas = g.ideas.slice(0, 5);
  const write = (id: string) => { const ids = g.plan([id]); if (ids[0]) { act.startPage(ids[0]); thread.add({ role: "agent", text: t("Started. I'm reading the top 10 and building the brief; you'll approve it before your AI writes."), card: { kind: "page", id: ids[0] } }); } };
  if (s.discovery === "running") return <Block tag={t("Keyword plan")} title={t("Finding keyword ideas")} meta={s.candidates.length ? t("{value1} so far", { value1: num(s.candidates.length) }) : undefined} open="ideas"><p className="text-body-regular text-text-secondary">{t("Reading {value1}, your competitors and what your buyers search for. Ideas show up here as they land.", { value1: s.context?.site ?? "your site" })}</p></Block>;
  if (!ideas.length) return (
    <Block tag={t("Keyword plan")} title={s.planError ? t("The keyword plan stopped") : t("No ideas yet")} meta={planPrice} open="ideas"
      footer={<>{s.planError && /wallet|credit|not enough/i.test(s.planError) && <AddMoneyButton />}<Primary label={s.planError ? t("Run it again") : t("Run the keyword plan")} variant={s.planError && /wallet|credit|not enough/i.test(s.planError) ? "secondary" : "primary"} price={planPrice} onClick={() => act.findKeywordIdeas()} /></>}>
      <p className="text-body-regular text-text-secondary">{s.planError ? (/search console/i.test(s.planError) ? t("The last run stopped. It doesn't need Search Console: run it again.") : stopReason(s.planError)) : t("The plan reads your site, market and competitors and ranks what to write by traffic you can win.")}</p>
    </Block>
  );
  return (
    <Block tag={t("Write next")} title={tn(ideas.length, "{count} idea ranked by traffic you can win", "{count} ideas ranked by traffic you can win")} open="ideas" flush>
      <div className="flex flex-col divide-y divide-separator-border">
        {ideas.map((c) => (
          <div key={c.id} className="flex flex-col gap-2 px-3 py-2 sm:flex-row sm:items-center">
            <div className="flex min-w-0 flex-1 flex-col">
              <span className="truncate text-body-medium text-text-primary" title={tx(c.why)}>{c.keyword}</span>
              <span className="text-body-2-regular text-text-tertiary tabular-nums">{num(c.volume)}{" SV · KD "}{c.kd}{c.position ? t(" · you're #{value1}", { value1: c.position }) : ""}{similarLine(c.related) && <span title={similarLine(c.related)!.hover}> · {similarLine(c.related)!.text}</span>}</span>
            </div>
            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <Primary label={t("Add to plan")} variant="ghost" onClick={() => g.plan([c.id])} />
              <Primary label={t("Write brief")} variant="secondary" price={BRIEF_PRICE} title={BRIEF_HOVER} onClick={() => write(c.id)} />
            </div>
          </div>
        ))}
      </div>
    </Block>
  );
}

const TEMPLATES = [msg("SERP based"), msg("Blog post"), msg("How-to guide"), msg("Comparison"), msg("Listicle")];

/** Write an article: keyword, template and who writes it, then Write the brief (price). More options open New content. */
function WriteCard({ keyword = "", thread, msgId }: { keyword?: string; thread: Thread; msgId?: string }) {
  const s = useStore();
  const { openArtifact } = useFrame();
  const [kw, setKw] = useState(keyword);
  const [tpl, setTpl] = useState(msg<string>("SERP based"));
  const [self, setSelf] = useState(false);
  const [done, setDone] = useState<string | null>(null);
  const k = kw.trim().toLowerCase();
  const c = k ? (s.candidates.find((x) => x.keyword === k) ?? scoreOwnKeyword(k)) : null;
  const existing = k ? s.pages.find((p) => p.keyword === k && p.state !== "stopped") : undefined;
  const create = () => {
    if (existing) { openArtifact(`page:${existing.id}`); return; }
    const id = act.newContent({ keyword: k, template: tpl, selfWrite: self, market: { country: s.context?.country ?? "", language: s.context?.language ?? "" }, from: msg("in the Search chat") });
    setDone(id);
    // The card becomes the page it started (kept in the thread), and the page opens on the right.
    if (msgId) thread.patch(msgId, { kind: "flow", flow: "article", pageId: id });
    else thread.add({ role: "agent", text: self ? t("Started. The brief is being built; then you write it in the editor.") : t("Started. I'm reading the top 10 and building the brief. You approve the outline, then your AI writes."), card: { kind: "flow", flow: "article", pageId: id } });
    openArtifact(`page:${id}`);
  };
  if (done) return <PageCard id={done} />;
  return (
    <Block tag={t("Write")} title={t("Write an article")}
      footer={<>
        <Primary label={existing ? t("Open it") : t("Write the brief")} price={existing ? undefined : BRIEF_PRICE} title={BRIEF_HOVER} disabled={!k} onClick={create} />
        <Primary label={t("More options")} variant="ghost" onClick={() => openArtifact(`new:${k}`)} />
      </>}>
      <div className="flex flex-col gap-3">
        <label className="flex flex-col gap-1">
          <span className="text-body-2-medium text-text-secondary">{t("Main keyword")}</span>
          <input value={kw} onChange={(e) => setKw(e.target.value)} placeholder={t("e.g. contract renewal reminders")} aria-label={t("Main keyword")}
            className="h-11 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary shadow-xs ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10" />
          {c && <span className="text-body-2-regular text-text-tertiary tabular-nums">{c.volume || c.kd ? t("{value1} SV · KD {value2}", { value1: num(c.volume), value2: c.kd }) : t("SV and KD come with the brief")}{existing ? t(" · already in your plan ({value1})", { value1: stageLabel(s, existing) }) : ""}</span>}
        </label>
        <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label={t("Template")}>
          {TEMPLATES.map((t) => (
            <button key={t} type="button" role="radio" aria-checked={tpl === t} onClick={() => setTpl(t)}
              className={cx("min-h-11 rounded-full px-3 text-body-2-medium ring-1 ring-inset transition-colors lg:min-h-8", tpl === t ? "bg-accent-500/12 text-accent-600 ring-accent-500/30" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-primary-hover")}>{tx(t)}</button>
          ))}
        </div>
        <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label={t("Who writes it")}>
          {([[false, t("Your AI writes it")], [true, t("Write it yourself")]] as const).map(([v, l]) => (
            <button key={String(v)} type="button" role="radio" aria-checked={self === v} onClick={() => setSelf(v)}
              className={cx("min-h-11 rounded-full px-3 text-body-2-medium ring-1 ring-inset transition-colors lg:min-h-8", self === v ? "bg-accent-500/12 text-accent-600 ring-accent-500/30" : "bg-background-primary-default text-text-secondary ring-border-button-default hover:bg-background-primary-hover")}>{tx(l)}</button>
          ))}
        </div>
      </div>
    </Block>
  );
}

/** One page: where it is and what's next, with Open. */
export function PageCard({ id }: { id: string }) {
  const s = useStore(); const { openArtifact } = useFrame();
  const p = s.pages.find((x) => x.id === id);
  if (!p) return <Block tag={t("Page")} title={t("This page isn't in your plan any more")} />;
  const tone = p.state === "published" ? "good" : ["review", "researching"].includes(p.state) ? "neutral" : "neutral";
  return (
    <Block tag={t("Page")} title={titleOf(p)} meta={<Status size="sm" tone={tone}>{tx(stageLabel(s, p) || t("Removed"))}</Status>} open={`page:${p.id}`}
      footer={<Primary label={t("Open")} variant="secondary" onClick={() => openArtifact(`page:${p.id}`)} />}>
      <p className="text-body-regular text-text-secondary"><span className="tabular-nums">{kwLine(p)}</span></p>
    </Block>
  );
}

function RankingsCard({ q }: { q?: string }) {
  const { openArtifact } = useFrame();
  const s = useStore(); const n = useSearchNumbers(s);
  if (!n.ready) return <Block tag={t("Rankings")} title={t("Reading Search Console…")} />;
  const connectBtn = <Primary label={t("Connect Search Console")} onClick={() => (isLive() ? window.location.assign("/agent?open=connections") : act.connect("searchConsole", true))} />;
  if (!n.connected && !n.moves.length) return (
    <Block tag={t("Rankings")} title={t("Connect Search Console")} footer={connectBtn}>
      <p className="text-body-regular text-text-secondary">{t("Clicks, impressions, CTR and positions come from your own Search Console. {value1}", { value1: n.error ? n.error.replace(/\.?$/, ".") : "" })}</p>
    </Block>
  );
  // Asked about one keyword that moved: the answer comes first, with likely reasons, connected or not (QA2).
  const asked = q ? n.moves.find((m) => q.includes(m.keyword.toLowerCase())) : undefined;
  if (!n.connected) return (
    <Block tag={t("Rankings")} title={t("Positions this week")} meta={t("Weekly rank check")} open="rankings" flush footer={<>{asked && asked.delta < 0 && asked.url ? <Primary label={t("See what changed")} variant="secondary" onClick={() => openArtifact(`refresh:${asked.url}`)} /> : null}{connectBtn}</>}>
      {asked && <p className="px-3 pt-2.5 text-body-regular text-text-primary">{t("“{value1}” is at #{value2}{value3}.", { value1: asked.keyword, value2: asked.pos, value3: asked.delta ? t(", {value1} {value2} since last week", { value1: asked.delta < 0 ? "down" : "up", value2: Math.abs(asked.delta) }) : "" })}</p>}
      {asked && asked.delta < 0 && <div className="px-3 pt-1.5"><p className="text-body-2-medium text-text-secondary">{t("Likely why")}</p><ul className="list-disc ps-5 text-body-regular text-text-secondary">{whyDrop(s, asked.keyword, asked.pos).map((w) => <li key={w}>{w}</li>)}</ul></div>}
      <p className="px-3 pt-2.5 text-body-regular text-text-secondary">{t("Clicks and CTR show once Search Console is connected (free).")}</p>
      <MovesTable moves={n.moves.slice(0, 5)} />
    </Block>
  );
  const named = q ? n.queries.find((x) => q.includes(x.key.toLowerCase())) : undefined;
  const namedUrl = named ? n.moves.find((m) => m.keyword === named.key)?.url : undefined;
  const d = pct(n.clicks.now, n.clicks.before);
  const why = named && named.dPosition && named.dPosition > 0 ? whyDrop(s, named.key, Math.round(named.position)) : [];
  const line = named
    ? t("“{value1}” is at #{value2}{value3}.", { value1: named.key, value2: Math.round(named.position), value3: named.dPosition ? t(", {value1} {value2} since the period before", { value1: named.dPosition > 0 ? t("down") : t("up"), value2: Math.abs(Math.round(named.dPosition)) }) : "" })
    : t("{value1} clicks{value2} · average position {value3} · CTR {value4}%.", { value1: num(n.clicks.now), value2: d ? ` (${d > 0 ? "+" : ""}${d}%)` : "", value3: n.position.now, value4: n.ctr });
  return (
    <Block tag={t("Rankings")} title={t("Rankings · {value1}", { value1: n.periodLabel.toLowerCase() })} meta={<span title={GSC_HOVER}>{t("From Search Console")}</span>} open="rankings" flush
      footer={named && named.dPosition && named.dPosition > 0 ? (namedUrl ? <><Primary label={t("See what changed")} variant="secondary" onClick={() => openArtifact(`refresh:${namedUrl}`)} /><span className="text-body-2-regular text-text-tertiary">{t("Its clicks, and how it scores against today's top 10, side by side.")}</span></> : <span className="text-body-2-regular text-text-tertiary">{t("To see why, Refresh a page compares it with today's top 10.")}</span>) : undefined}>
      <p className="px-3 pt-2.5 text-body-regular text-text-secondary">{line}</p>
      {why.length > 0 && <div className="px-3 pt-1.5"><p className="text-body-2-medium text-text-secondary">{t("Likely why")}</p><ul className="list-disc ps-5 text-body-regular text-text-secondary">{why.map((w) => <li key={w}>{w}</li>)}</ul></div>}
      <MovesTable moves={n.moves.slice(0, 5)} />
    </Block>
  );
}

/** What the data says about a drop (QA2: "why did X drop" restated the number): who now ranks above you, an AI Overview
 *  taking clicks, and how old your page is. "Likely", because Google doesn't say; See what changed checks the page. */
function whyDrop(s: State, keyword: string, pos: number): string[] {
  const out: string[] = [];
  const c = s.candidates.find((x) => x.keyword === keyword);
  const above = Object.entries(c?.ranks ?? {}).filter(([k, v]) => k !== "you" && typeof v === "number" && v < pos).sort((a, b) => (a[1] as number) - (b[1] as number)).slice(0, 2);
  if (above.length) out.push(t("{value1}, above you.", { value1: above.map(([k, v]) => t("{k} is #{v}", { k, v })).join(" and ") }));
  if (c?.aiOverview) out.push(t("Google shows an AI Overview for this search, which takes clicks before the results."));
  const p = s.pages.find((x) => x.keyword === keyword && x.state === "published");
  const at = p?.publish?.publishedAt ? new Date(p.publish.publishedAt) : null;
  if (at && !Number.isNaN(at.getTime())) { const months = Math.floor((Date.now() - at.getTime()) / (30 * 86_400_000)); if (months >= 3) out.push(tn(months, "Your page hasn't changed in {count} month; newer pages often move up.", "Your page hasn't changed in {count} months; newer pages often move up.")); }
  if (!out.length) out.push(t("Nothing in your data explains it yet. See what changed checks your page against today's top 10."));
  return out;
}

function AiCard({ thread, q }: { thread: Thread; q?: string }) {
  const s = useStore(); const vis = useVis(s);
  // Asked about one assistant: its answers only.
  const engine = !q ? "" : /chatgpt|openai/.test(q) ? "ChatGPT" : /gemini/.test(q) ? "Gemini" : /overview|google/.test(q) ? "AI Overview" : "";
  const pool = engine ? vis.answers.filter((a) => a.engine.toLowerCase().includes(engine.toLowerCase())) : vis.answers;
  const missing = missingByQuestion(pool).slice(0, 4);
  const brief = (q: string) => { const id = act.addOwn(q, { plan: true }); if (id) { act.startPage(id); thread.add({ role: "agent", text: t("Started the brief for that question."), card: { kind: "page", id } }); } };
  if (!s.prompts.length) return <PromptsPicker onKept={() => thread.add({ role: "agent", card: { kind: "ai" } })} />;
  if (!vis.answers.length) return isLive() ? <FirstCheck /> : <Block tag={t("AI answers")} title={t("Not checked yet")} open="ai"><p className="text-body-regular text-text-secondary">{tn(s.prompts.length, "Every Monday I ask ChatGPT, Gemini and Google's AI Overview the {count} question your buyers ask, 3 times each.", "Every Monday I ask ChatGPT, Gemini and Google's AI Overview the {count} questions your buyers ask, 3 times each.")}</p></Block>;
  return (
    <Block tag={t("AI answers")} title={t("Named in {value1}% of AI answers", { value1: vis.you.mention })} meta={tn(vis.answers.length, "{count} answer", "{count} answers")} open="ai" flush>
      <p className="px-3 pt-2.5 text-body-regular text-text-secondary">{missing.length ? t("These answers name competitors, not you:") : t("You're named wherever competitors are.")}</p>
      <p className="px-3 text-body-2-regular text-text-tertiary">{RUNS_LINE}</p>
      <div className="flex flex-col divide-y divide-separator-border">
        {missing.map((a) => (
          <div key={a.question} className="flex flex-col gap-2 px-3 py-2 sm:flex-row sm:items-center">
            <div className="flex min-w-0 flex-1 flex-col"><span className="line-clamp-2 text-body-medium text-text-primary" title={a.question}>{a.question}</span><span className="flex min-w-0 items-center gap-1.5 text-body-2-regular text-text-tertiary"><span className="flex shrink-0 -space-x-1">{a.engines.map((e) => <EngineMark key={e} engine={e} size={14} />)}</span><span className="truncate">{tn(a.engines.length, "{value1} name {value3}, not you", "{value1} names {value3}, not you", { value1: a.engines.join(", "), value3: a.brands.slice(0, 3).join(", ") })}</span></span></div>
            <Primary label={t("Write brief")} variant="secondary" price={BRIEF_PRICE} title={BRIEF_HOVER} onClick={() => brief(a.question)} />
          </div>
        ))}
      </div>
    </Block>
  );
}

function PlanCard() {
  const s = useStore(); const { openArtifact } = useFrame();
  const { total: planN, rows } = planBreakdown(s.pages);
  return (
    // One quiet line, not a row of stat boxes (QA grades 2).
    <Block tag={t("Plan")} title={tn(planN, "{count} page in the plan", "{count} pages in the plan")} meta={t("{value1} a month", { value1: s.cadence })} open="plan"
      footer={<Primary label={t("Open the plan")} variant="secondary" onClick={() => openArtifact("plan")} />}>
      <p className="text-body-regular text-text-secondary tabular-nums">{rows.filter(([, v]) => v > 0).map(([l, v]) => `${v} ${l.toLowerCase()}`).join(" · ") || t("Nothing planned yet")}</p>
    </Block>
  );
}

function SetupCard({ compact = false }: { compact?: boolean }) {
  const s = useStore();
  const pub = publishWord(s);
  const aiName = aiNameOf(useAI().view?.writer) || (isLive() ? "" : s.connections.claude ? "Claude" : "");
  const pubMark = publishMarkOf(s.connections.publish?.kind);
  // A real company set up with the Chief (live-first-run.tsx): its site and the AI on the computer count here too, or a
  // new person saw "Asked later" for what they had just answered.
  const company = useDataView("frame.company").data?.summary.company;
  const site = s.context?.site || (isLive() ? company?.site ?? "" : "");
  const aiOn = s.connections.claude || (isLive() && !!aiName);
  const rows: [string, boolean, string, React.ReactNode][] = [
    [msg("Your site"), !!site, site || msg("Not set"), site ? <SiteLogo domain={site} size={16} /> : <span className="size-4 shrink-0" />],
    [msg("Market"), !!s.context?.country, s.context?.country ? `${s.context.country} · ${s.context.countryGuessed ? t("our guess") : s.context.language ?? ""}` : t("Not set"), <span key="m" className="size-4 shrink-0" />],
    ["Search Console", s.connections.searchConsole, s.connections.searchConsole ? msg("Connected") : msg("Asked when Rankings or Refresh need it"), <BrandMark key="g" name="Search Console" size={16} />],
    [msg("Your AI"), aiOn, aiOn ? (aiName ? t("{aiName} · connected", { aiName }) : msg("Connected")) : msg("Asked before the first draft"), aiName ? <BrandMark key="a" name={aiName} size={16} /> : <span key="a" className="size-4 shrink-0" />],
    [msg("Where pages go"), pub.on, pub.on ? pub.text : msg("Asked at the first approved draft"), pubMark ? <BrandMark key="p" name={pubMark} size={16} /> : <span key="p" className="size-4 shrink-0" />],
    [msg("Pace"), true, t("{value1} · {value2} a month", { value1: paceLabel(s.cadence).replace(/^./, (c) => c.toUpperCase()), value2: s.cadence }), <span key="pa" className="size-4 shrink-0" />],
  ];
  const left = rows.filter((r) => !r[1]).length; // not-a-count: setup steps from the store (moves with the Search store)
  return (
    <Block tag={t("Setup")} title={left ? tn(left, "{count} step left · each asked when a job needs it", "{count} steps left · each asked when a job needs it") : t("Search is set up")} open="setup">
      <div className="flex flex-col">
        {(compact ? rows.filter((r) => !r[1]) : rows).map(([l, ok, v, mark]) => (
          <div key={l} className="flex min-h-9 items-center gap-3">
            <span className="flex flex-1 shrink-0 items-center gap-2 text-body-regular whitespace-nowrap text-text-secondary">{mark}{tx(l)}</span>
            {/* Not set yet: one short word on the row (the card's title says each is asked when a job needs it), the when in the hover. */}
            <span title={ok ? undefined : v} className="min-w-0"><Status size="sm" tone={ok ? "good" : "neutral"} className="h-auto max-w-full py-0.5 text-end whitespace-normal">{ok ? v : t("Asked later")}</Status></span>
          </div>
        ))}
      </div>
    </Block>
  );
}

function RepurposeCard() {
  const s = useStore(); const { openArtifact } = useFrame();
  const ready = s.pages.filter((p) => ["approved", "pr", "published"].includes(p.state)).slice(0, 5);
  if (!ready.length) return <Block tag={t("Repurpose")} title={t("Nothing approved yet")}><p className="text-body-regular text-text-secondary">{t("Once you approve a draft, your AI turns it into LinkedIn posts, a carousel, an X thread and a newsletter section.")}</p></Block>;
  return (
    <Block tag={t("Repurpose")} title={t("Pick a page")} flush>
      <div className="flex flex-col divide-y divide-separator-border">
        {ready.map((p) => (
          <div key={p.id} className="flex flex-col gap-2 px-3 py-2 sm:flex-row sm:items-center">
            <div className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{titleOf(p)}</span><span className="text-body-2-regular text-text-tertiary">{p.repurpose?.length ? t("{value1} of {value2} sent", { value1: p.repurpose.filter((r) => r.state !== "draft").length, value2: p.repurpose.length }) : t("Not repurposed yet")}</span></div>
            <Primary label={t("Repurpose")} variant="secondary" onClick={() => { act.startRepurpose(p.id); flowPage("repurpose", p.id); openArtifact(`repurpose:${p.id}`); }} />
          </div>
        ))}
      </div>
    </Block>
  );
}

function RefreshCard() {
  const s = useStore(); const n = useSearchNumbers(s); const { openArtifact } = useFrame();
  // Only pages live long enough to judge (4+ weeks of results, or published 28+ days ago): never one that went live
  // minutes ago.
  const settled = (p: State["pages"][number]) => (p.results?.weeks.length ?? 0) >= 4 || (!!p.publish?.publishedAt && Date.now() - Date.parse(p.publish.publishedAt) > 28 * 86_400_000);
  const mine = s.pages.filter((p) => p.state === "published" && settled(p)).slice(0, 3);
  const losing = n.losing.slice(0, 5);
  const connect = <Primary label={t("Connect Search Console")} onClick={() => (isLive() ? window.location.assign("/agent?open=connections") : act.connect("searchConsole", true))} />;
  return (
    <Block tag={t("Refresh")} title={n.connected ? (losing.length ? t("Pages losing clicks") : t("No pages losing clicks")) : t("Which pages are slipping?")} meta={n.connected ? <span title={GSC_HOVER}>{t("from Search Console")}</span> : undefined} flush
      footer={!n.connected ? connect : undefined}>
      {!n.connected && <p className="px-3 pt-2.5 pb-1 text-body-regular text-text-secondary">{t("This is the job that needs Search Console: it shows each page's clicks now vs before, so I can find the ones slipping. One sign-in, free.")}</p>}
      <div className="flex flex-col divide-y divide-separator-border">
        {losing.map((p) => (
          <div key={p.url} className="flex flex-col gap-1.5 px-3 py-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{p.url === "/" ? t("Home page (/)") : p.url}</span><span className="text-body-2-regular text-text-tertiary tabular-nums" title={GSC_HOVER}>{t("{value1} clicks · {value2} · {value3} fewer{value4}", { value1: num(p.clicks), value2: n.losingLabel.toLowerCase(), value3: num(Math.abs(p.change)), value4: p.pos ? ` · #${p.pos}` : "" })}</span></span>
            <Primary label={t("See what changed")} variant="secondary" onClick={() => openArtifact(`refresh:${p.url}`)} />
          </div>
        ))}
        {mine.map((p) => (
          <div key={p.id} className="flex flex-col gap-1.5 px-3 py-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{titleOf(p)}</span><span className="text-body-2-regular text-text-tertiary tabular-nums">{t("Yours · {value1}", { value1: p.results?.weeks.at(-1)?.position ? t("#{value1} this week", { value1: p.results.weeks.at(-1)!.position }) : "live" })}</span></span>
            <Primary label={t("Refresh it")} variant="secondary" price={BRIEF_PRICE} title={BRIEF_HOVER} onClick={() => { act.refreshPage(p.id); flowPage("refresh", p.id); openArtifact(`page:${p.id}`); }} />
          </div>
        ))}
      </div>
    </Block>
  );
}

/** After a competitor read: the keywords they rank top 10 for that you don't, with one Add to plan. */
function GapsCard({ card, msgId, thread }: { card: Extract<Card, { kind: "gaps" }>; msgId: string; thread: Thread }) {
  const s = useStore();
  type Gap = { k: string; sv: number; kd: number | null; who: string; pos: number };
  const [gaps, setGaps] = useState<Gap[] | null>(null);
  useEffect(() => {
    if (card.done) return;
    if (!isLive()) {
      // Demo: what the competitors rank for that you don't (the demo's competitor read).
      const inPlan = new Set([...s.pages.filter((p) => p.state !== "stopped").map((p) => keywordKey(p.keyword)), ...s.candidates.filter((c) => c.section === "new" || c.section === "quick").map((c) => c.keyword)]);
      setGaps(demoCompetitorOnly().filter((g) => g.fit >= 2 && !inPlan.has(keywordKey(g.keyword))).map((g) => ({ k: g.keyword, sv: g.volume, kd: g.kd, who: g.who, pos: g.pos })));
      return;
    }
    // One read; a changed read arrives as a data signal (the adapter's live channel), never by polling.
    {
      live("search.live.competitors", {}).then(({ body: j }) => {
        if (j?.running) return;
        const mineKw = new Set<string>(); const out = new Map<string, Gap>();
        for (const m of j?.markets ?? []) for (const site of m.sites ?? []) if (site.mine) for (const k of site.keywords ?? []) mineKw.add(String(k.k));
        for (const m of j?.markets ?? []) for (const site of m.sites ?? []) if (!site.mine) for (const k of site.keywords ?? []) if (k.pos > 0 && k.pos <= 10 && !k.brand && !mineKw.has(k.k) && !out.has(k.k)) out.set(k.k, { k: k.k, sv: k.sv, kd: k.kd, who: site.domain, pos: k.pos });
        const inPlan = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => keywordKey(p.keyword)));
        setGaps([...out.values()].filter((g) => !inPlan.has(keywordKey(g.k))).sort((a, b) => b.sv - a.sv).slice(0, 10));
      }).catch(() => {});
    }
  }, [card.done, s.pages]);
  if (card.done) return <Block tag={t("Competitors")} title={tn(card.done, "Added {count} gap to the plan", "Added {count} gaps to the plan")} open="plan" />;
  if (!gaps) return <Block tag={t("Competitors")} title={t("Reading your competitors…")} meta={<RunningDot />} />;
  const add = () => { for (const g of gaps) act.addFromCompetitor(g.k, demoTopic(g.k), g.sv, g.kd ?? 0, g.who, g.pos, 2); act.planKeywords(act.candidateIds(gaps.map((g) => g.k))); thread.patch(msgId, { kind: "gaps", done: gaps.length }); };
  return (
    <Block tag={t("Competitors")} title={gaps.length ? tn(gaps.length, "Found {count} new gap", "Found {count} new gaps") : t("No new gaps")} open="ideas" flush
      footer={gaps.length ? <Primary label={t("Add {value1} to the plan", { value1: gaps.length })} onClick={add} /> : undefined}>
      <div className="flex flex-col divide-y divide-separator-border">
        {gaps.slice(0, 5).map((g) => <div key={g.k} className="flex min-h-10 items-center gap-3 px-3 py-1.5"><span className="min-w-0 flex-1 truncate text-body-regular text-text-primary">{g.k}</span><span className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary tabular-nums">{t("{value1} SV ·", { value1: num(g.sv) })} <SiteLogo domain={g.who} size={14} />{g.who} #{g.pos}</span></div>)}
      </div>
    </Block>
  );
}

function CompetitorsCard({ thread }: { thread: Thread }) {
  const s = useStore(); const { openArtifact } = useFrame();
  const price = usePrice("search.competitor_research", Math.max(1, s.competitors.length));
  const on = s.competitors.filter((c) => c.on);
  return (
    <Block tag={t("Competitors")} title={on.length ? tn(s.competitors.length, "{value1} of {count} competitor watched", "{value1} of {count} competitors watched", { value1: on.length }) : s.competitors.length ? tn(s.competitors.length, "{count} competitor found · not watching any yet", "{count} competitors found · not watching any yet") : t("No competitors yet")} open="competitors"
      footer={<><Primary label={t("Find their keyword gaps")} price={isLive() ? price : undefined} disabled={isLive() && s.compRead?.state === "running"} onClick={() => {
        if (!isLive()) { act.markCompetitorsRead(s.competitors.map((c) => c.domain)); for (const c of s.competitors.filter((x) => !x.on)) act.toggleCompetitor(c.domain); thread.add({ role: "agent", text: t("Reading your competitors. Here's what they rank for that you don't."), card: { kind: "gaps" } }); return; }
        // Live: nothing is marked read until the run finishes; a refusal posts its stop (with Add money).
        void act.readCompetitorsLive(s.competitors.map((c) => c.domain)).then((r) => { if (r.ok) thread.add({ role: "agent", text: t("Reading your competitors now. What they rank for that you don't shows up here when it's done.") }); });
      }} /><Primary label={t("See all competitors")} variant="secondary" onClick={() => openArtifact("competitors")} /></>}>
      {s.competitors.length ? (
        <div className="flex flex-wrap gap-1.5">
          {s.competitors.slice(0, 6).map((c) => (
            <span key={c.domain} className={cx("flex h-8 items-center gap-1.5 rounded-full ps-1.5 pe-3 text-body-2-regular ring-1 ring-inset ring-separator-border", c.on ? "text-text-primary" : "text-text-tertiary")} title={c.on ? t("Watched") : t("Not watched")}>
              <SiteLogo domain={c.domain} size={18} className="rounded-full" />{c.domain}
            </span>
          ))}
        </div>
      ) : <p className="text-body-regular text-text-secondary">{t("No competitors yet. Add the sites you lose deals to.")}</p>}
    </Block>
  );
}

function SimpleOpen({ tag, title, line, open, primary = "Open" }: { tag: string; title: string; line: string; open: string; primary?: string }) {
  const { openArtifact } = useFrame();
  return <Block tag={tag} title={title} open={open} footer={<Primary label={primary} variant="secondary" onClick={() => openArtifact(open)} />}><p className="text-body-regular text-text-secondary">{line}</p></Block>;
}

function HelpCard({ onFlow, q }: { onFlow: (id: FlowId) => void; q?: string }) {
  // Asked something specific: the 3 closest flows; "help": all of them.
  const words = (q ?? "").toLowerCase().split(/\W+/).filter((w) => w.length > 3);
  const scored = FLOWS.map((f) => ({ f, n: words.filter((w) => `${f.name} ${f.line}`.toLowerCase().includes(w)).length }));
  const list = q ? [...scored].sort((a, b) => b.n - a.n).slice(0, 3).map((x) => x.f) : FLOWS;
  return (
    <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
      {list.map((f) => (
        <button key={f.id} type="button" onClick={() => onFlow(f.id)} className="flex min-h-11 cursor-pointer flex-col items-start rounded-2xl border border-separator-border bg-background-primary-default p-3 text-start transition-colors hover:bg-background-primary-hover">
          <span className="flex w-full items-center gap-1.5 text-body-medium text-text-primary"><RiFlowChart className="size-4 text-foreground-icon-secondary" aria-hidden />{tx(f.name)}<span className="ms-auto shrink-0 ps-2 text-body-2-regular whitespace-nowrap text-text-tertiary tabular-nums">{tx(f.short)}</span></span>
          <span className="text-body-2-regular text-text-tertiary">{tx(f.line)}</span>
        </button>
      ))}
    </div>
  );
}

/** Small talk and settings asked in plain words, answered without a flow. */
function quickAnswer(text: string): { text?: string; card?: Card } | null {
  const textValue = text.toLowerCase().trim().replace(/[!.?]+$/, "");
  if (/^(hi|hey|hello|good (morning|afternoon|evening)|yo)\b/.test(textValue) && textValue.split(/\s+/).length <= 4) return { text: t("Hi! What do you need? Write an article, check rankings, or ask me anything about your search.") };
  if (/^(thanks|thank you|thx|cheers|great|perfect|ok|okay|cool)\b/.test(textValue) && textValue.split(/\s+/).length <= 4) return { text: t("You're welcome.") };
  if (/\b(spent|spend|spending|cost me|how much (have|did) (i|we))\b/.test(textValue)) return { card: { kind: "spend" } };
  if (/\b(resume|unpause|start again)\b/.test(textValue)) return { card: { kind: "pause", on: false } };
  if (/\b(pause|stop everything|stop search|hold everything)\b/.test(textValue)) return { card: { kind: "pause", on: true } };
  const pace = paceFrom(textValue);
  if (pace) return { card: { kind: "pace", n: pace } };
  if (/\b(upload|spreadsheet|csv|google sheet|content plan file|import (my|a|our) (content )?plan)\b/.test(textValue)) return { text: t("Upload your plan: a spreadsheet, CSV or Google Sheet. You check the rows before anything is added."), card: { kind: "upload" } };
  return null;
}

/** What Search spent: this month and today, in dollars, from your own activity. */
function SpendCard() {
  const { openSettings } = useFrame();
  const [d, setD] = useState<{ today: number; month: number; rows: number } | null | "none">(isLive() ? null : "none");
  useEffect(() => {
    if (!isLive()) return; let on = true;
    live("search.live.activity", {}).then((r) => (r.ok ? r.body : null)).then((j) => {
      if (!on) return; if (!j?.rows) { setD("none"); return; }
      const rows = j.rows as { at: string; credits?: number }[]; const day = new Date().toDateString(); const m = new Date();
      const inMonth = rows.filter((r) => { const x = new Date(r.at); return x.getMonth() === m.getMonth() && x.getFullYear() === m.getFullYear(); });
      setD({ today: rows.filter((r) => new Date(r.at).toDateString() === day).reduce((n, r) => n + (r.credits ?? 0), 0) / 100, month: inMonth.reduce((n, r) => n + (r.credits ?? 0), 0) / 100, rows: inMonth.length });
    }).catch(() => on && setD("none"));
    return () => { on = false; };
  }, []);
  if (d === null) return <Block tag={t("Spend")} title={t("Adding it up…")} />;
  if (d === "none") return (
    <Block tag={t("Spend")} title={isLive() ? t("Nothing spent yet") : t("$0 · the demo spends nothing")} footer={<Primary label={t("Open your data keys")} variant="secondary" onClick={() => openSettings("providers")} />}>
      <p className="text-body-regular text-text-secondary">{t("Every paid step shows its price before it runs, and it's billed to your own data key.")}</p>
      <RunsRan intro={isLive() ? undefined : t("What a month of runs looks like for the demo company, and the data tools behind each:")} />
    </Block>
  );
  return (
    <Block tag={t("Spend")} title={t("{value1} on Search this month", { value1: usdText(d.month) })} meta={t("{value1} today", { value1: usdText(d.today) })} footer={<Primary label={t("Open your data keys")} variant="secondary" onClick={() => openSettings("providers")} />}>
      <p className="text-body-regular text-text-secondary tabular-nums">{tn(d.rows, "{count} paid step this month, billed to your own data key at its price.", "{count} paid steps this month, billed to your own data key at its price.")}</p>
      <RunsRan />
    </Block>
  );
}

/**
 * What the money ran on (SPEC decision 1): each paid run with the data tools it tried, including
 * one that was out of capacity and the backup that answered, each with its own cost — the same chain the old
 * Search shows in History (components/wallet.tsx). Live reads the charges; the demo shows Fernway's month.
 * Nothing here names where the data is bought: the gateway, treg and resellers never reach a screen.
 */
function RunsRan({ intro }: { intro?: string }) {
  const runs = useRunCharges();
  if (runs === null) return null;
  if (!runs.length) {
    return <p data-empty-state className="text-body-2-regular text-text-tertiary">{t("No run has recorded its data tools yet. The next paid run names every tool it tries, with what each costs.")}</p>;
  }
  return (
    <div className="flex flex-col gap-1.5">
      {intro && <p className="text-body-2-regular text-text-tertiary">{intro}</p>}
      {runs.slice(0, 5).map((r) => <DataTools key={r.id} src={r.sources} label={r.what} />)}
    </div>
  );
}

/** Pause or resume all of Search (the profile's switch), confirmed first. */
function PauseCard({ on, msgId, thread, done }: { on: boolean; msgId: string; thread: Thread; done?: boolean }) {
  const s = useStore();
  if (done || s.paused === on) return <Block tag={t("Search")} title={s.paused ? t("Search is paused") : t("Search is running")}><p className="text-body-regular text-text-secondary">{s.paused ? t("Nothing new starts. Rankings and AI answers are still checked.") : t("New pages start at your pace.")}</p></Block>;
  return (
    <Block tag={t("Search")} title={on ? t("Pause Search?") : t("Resume Search?")} footer={<Primary label={on ? t("Pause Search") : t("Resume Search")} onClick={() => { act.pauseAll(on); thread.patch(msgId, { kind: "pause", on, done: true }); }} />}>
      <p className="text-body-regular text-text-secondary">{on ? t("Nothing new starts until you resume. Rankings and AI answers keep being checked.") : t("New pages start again at your pace.")}</p>
    </Block>
  );
}

/** Change the pace (new pages started a month), confirmed first. */
function PaceCard({ n, msgId, thread, done }: { n: number; msgId: string; thread: Thread; done?: boolean }) {
  const s = useStore();
  const v = Math.max(1, Math.min(30, n));
  if (done) return <Block tag={t("Pace")} title={t("Pace set to {v} new pages a month", { v })} />;
  // Asked for the pace it already has: say so, with the other paces one click away (QA2: asked to "change" 4 to 4).
  if (v === s.cadence) return (
    <Block tag={t("Pace")} title={t("Your pace is already {v} new pages a month", { v })} footer={<>{[2, 4, 8, 12].filter((x) => x !== v).map((x) => <Primary key={x} label={t("{x} a month", { x })} variant="secondary" onClick={() => { act.setCadence(x); thread.patch(msgId, { kind: "pace", n: x, done: true }); }} />)}</>}>
      <p className="text-body-regular text-text-secondary">{t("Pick another pace below, or say a number (“8 a month”).")}</p>
    </Block>
  );
  return (
    <Block tag={t("Pace")} title={t("Change the pace to {v} new pages a month?", { v })} meta={t("now {value1} a month", { value1: s.cadence })} footer={<Primary label={t("Set {v} a month", { v })} onClick={() => { act.setCadence(v); thread.patch(msgId, { kind: "pace", n: v, done: true }); }} />}>
      <p className="text-body-regular text-text-secondary">{t("Planned pages get new start dates to match. Nothing already started changes.")}</p>
    </Block>
  );
}

/** Upload a content plan: the same upload as Content (file, Google link or paste), checked row by row. */
function UploadCard({ thread }: { thread: Thread }) {
  // Added rows are said in the chat, with the plan to open.
  const { openArtifact } = useFrame();
  void thread;
  return <Block tag={t("Plan")} title={t("Upload a content plan")} footer={<Primary label={t("Upload a plan")} onClick={() => openArtifact("upload")} />}><p className="text-body-regular text-text-secondary">{t("A sheet, a document, a link or pasted text. You check each row before anything is added.")}</p></Block>;
}

/** A flow's first card: the step that starts it (the rest follow in the chat and the panel). */
function FlowCard({ flow, thread, onAsk, msgId, pageId, keyword }: { flow: FlowId; thread: Thread; onAsk: (t: string) => void; msgId?: string; pageId?: string; keyword?: string }) {
  void onAsk;
  const s = useStore();
  const f = flowOf(flow);
  const { state: frame, openArtifact } = useFrame();
  // Refresh: a page picked and its "What changed" open is step 2, before any rewrite exists.
  // Competitors: done once its gaps were added to the plan in this chat (QA2: stayed on step 3 after "Added 4 gaps").
  const gapsAdded = flow === "competitors" && thread.msgs.some((m) => m.card?.kind === "gaps" && !!m.card.done && (!msgId || m.at >= (thread.msgs.find((x) => x.id === msgId)?.at ?? 0)));
  const at = gapsAdded ? 3 : flow === "refresh" && !pageId && frame.open.some((x) => x.startsWith("refresh:")) ? 1 : flowAt(flow, s, pageId);
  const done = at >= f.steps.length;
  const page = pageId ? s.pages.find((x) => x.id === pageId) : undefined;
  // One card per flow once it has a page (the bar: few, light cards): the steps, the page and Open together.
  if (page) return (
    <Block tag={t("Flow")} title={titleOf(page)} meta={done ? t("Done") : t("Step {value1} of {value2}", { value1: at + 1, value2: f.steps.length })} open={`page:${page.id}`}
      footer={<Primary label={t("Open")} variant="secondary" onClick={() => openArtifact(`page:${page.id}`)} />}>
      <div className="flex flex-col gap-2.5">
        <span className="text-body-2-regular text-text-tertiary tabular-nums">{tx(f.name)} · {kwLine(page)}</span>
        <FlowSteps flow={f} at={at} />
      </div>
    </Block>
  );
  // The job's own card carries the steps under its title: one card per job.
  return (
    <BlockLead.Provider value={{ node: <FlowSteps flow={f} at={at} />, meta: done ? t("Done") : t("Step {step} of {total}", { step: at + 1, total: f.steps.length }) }}>
      <FlowBody flow={flow} thread={thread} msgId={msgId} keyword={keyword} />
    </BlockLead.Provider>
  );
}

function FlowBody({ flow, thread, msgId, keyword }: { flow: FlowId; thread: Thread; msgId?: string; keyword?: string }) {
  switch (flow) {
    case "setup": return <SetupCard />;
    case "keywords": return <IdeasCard thread={thread} />;
    case "article": return <WriteCard thread={thread} msgId={msgId} keyword={keyword} />;
    case "import": return <SimpleOpen tag={t("Bring in")} title={t("Bring in an article")} line={t("Word, Markdown or HTML files, or the link to the page.")} open="import" primary={t("Paste or upload it")} />;
    case "refresh": return <RefreshCard />;
    case "rankings": return <RankingsCard />;
    case "ai": return <AiCard thread={thread} />;
    case "competitors": return <CompetitorsCard thread={thread} />;
    case "repurpose": return <RepurposeCard />;
  }
}

/** Live: a typed message answered by Search's AI turn (chief.ask with Search's tools: the person's own Claude Code in
 *  the Mac app, else the company AI), shown as every agent's chat shows it (words as they come, Stop, Approve, Continue,
 *  the fix when the AI couldn't answer). Sent once per message: the ask's id is kept on the message, so a reload only
 *  shows its answer. */
function AskCard({ card, msgId, thread }: { card: Extract<Card, { kind: "ask" }>; msgId: string; thread: Thread }) {
  const q = card.q ?? card.text ?? "";
  const busy = useRef(false);
  useEffect(() => {
    if (!card.pending || card.msg || busy.current || !q) return;
    busy.current = true;
    const chat = card.chat ?? thread.chatId;
    thread.keep(); // before it goes: coming back opens this chat
    const history = turnsOf(thread.msgs.filter((m) => m.id !== msgId).map((m) => (m.role === "you" ? { you: m.text ?? "" } : { say: m.text ?? (m.card?.kind === "ask" ? undefined : "") })));
    const key = card.key ?? newSendKey();
    thread.patch(msgId, { ...card, q, chat, key, sent: Date.now() });
    void askAi("search", q, history, chat, key, { unkept: true }).then(
      (id) => thread.patch(msgId, id ? { kind: "ask", q, chat, msg: id, pending: false } : { kind: "ask", q, pending: false, noAi: true }),
      (e: Error) => thread.patch(msgId, { kind: "ask", q, chat, key, pending: false, error: e?.message || t("That didn't go through. Try again.") }),
    ).finally(() => { busy.current = false; });
  }, [card, msgId, thread, q]);
  const retry = () => thread.patch(msgId, { kind: "ask", q, chat: card.chat, key: card.key, pending: true });
  if (card.msg) return <AskReply id={card.msg} chatId={card.chat} agent="search" saved={card.saved} />;
  if (card.noAi) return <div className="flex flex-col gap-2"><p className="text-body-regular text-text-secondary">{t("Your AI didn't take that. Check Settings › Your AI, then send it again.")}</p><FrameCard c={{ k: "ai-fix", why: "account" }} /></div>;
  if (card.error) return <Block tag={t("Your AI")} title={t("Not sent")} footer={<Primary label={t("Try again")} variant="secondary" onClick={retry} />}><p className="text-body-regular text-text-secondary">{tx(card.error)}</p></Block>;
  return <AskReply id="" chatId={card.chat} agent="search" />;
}

/** "Did you mean": the 3 closest things Search (or any agent) can do, from the shared intent router. Never "I can't". */
function ClosestCard({ ids }: { ids: string[] }) {
  const list = ids.map((id) => allIntents().find((i) => i.id === id)).filter((i): i is NonNullable<typeof i> => !!i);
  return (
    <div className="flex flex-col items-start gap-1 ps-1">
      {list.map((i) => (
        <button key={i.id} type="button" onClick={i.go} className="-ms-2 flex min-h-10 cursor-pointer flex-col items-start rounded-lg px-2 py-1 text-start hover:bg-background-secondary-hover">
          <span className="text-body-regular text-text-primary">{tx(i.label)}</span>{i.sub && <span className="text-body-2-regular text-text-tertiary">{i.sub}</span>}
        </button>
      ))}
    </div>
  );
}
