"use client";
// A chat on screen catches up with the server: the server's saved messages are what the chat is,
// so every agent's chat reads them again when it opens or is opened again (Past chats, the chat already open
// included), when the window comes back (focus, the tab shown again), and when the live channel says an ask changed
// (a question asked in the same chat from another window). Each screen merges what it reads by the message's seq or
// its job, keeping what only this window has (a send still on its way, "Not sent" with Retry, a flow card).
import { useEffect, useRef } from "react";
import { adapter } from "@/lib/data";
import type { ChatMsgRow } from "@/contracts/frame";
import { OPEN_CHAT } from "./past-chats";
import { whenVisible } from "@/lib/poll";

/** The views whose change can mean new messages in an open chat (every ask is a job: its writes signal chief.asks). */
const CHAT_KEYS = new Set(["chief.asks", "chief.chat"]);
const relevant = (key: readonly unknown[]) => key.length === 0 || (key[0] === "view" && (key.length === 1 || CHAT_KEYS.has(String(key[1]))));

/** Ask an open chat to read its saved messages now (a message the server just added to it, like the Chief's first one). */
export const SYNC_CHAT = "agent-frame:sync-chat";
export function syncChat(agent: string, id: string) { window.dispatchEvent(new CustomEvent(SYNC_CHAT, { detail: { agent, id } })); }

/** Runs `sync` when the chat `chatId` of `agent` should catch up with the server: Past chats opens it (also when it's
 *  the chat already open), the window gets focus or is shown again, or an ask changed on the server (a little later,
 *  once a burst of changes settles, and only while the tab is visible). Not on mount: the screen's own first load. */
export function useChatSync(agent: string, chatId: string, on: boolean, sync: () => void) {
  const fn = useRef(sync); fn.current = sync;
  useEffect(() => {
    if (!on) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let cancelVisible: (() => void) | undefined;
    const soon = () => {
      clearTimeout(timer); cancelVisible?.();
      timer = setTimeout(() => { cancelVisible = whenVisible(() => fn.current()); }, 800); /* ui-timer: one read after a burst of changes */
    };
    const onOpen = (e: Event) => { const d = (e as CustomEvent<{ agent: string; id: string }>).detail; if (d?.agent === agent && d.id === chatId) fn.current(); };
    const onShown = () => { if (document.visibilityState === "visible") soon(); };
    const off = adapter.subscribe((key) => { if (relevant(key)) soon(); });
    window.addEventListener(OPEN_CHAT, onOpen);
    window.addEventListener(SYNC_CHAT, onOpen);
    window.addEventListener("focus", onShown);
    document.addEventListener("visibilitychange", onShown);
    return () => {
      clearTimeout(timer); cancelVisible?.(); off();
      window.removeEventListener(OPEN_CHAT, onOpen);
      window.removeEventListener(SYNC_CHAT, onOpen);
      window.removeEventListener("focus", onShown);
      document.removeEventListener("visibilitychange", onShown);
    };
  }, [agent, chatId, on]);
}

/** The newest page read again, merged into what's shown: the server's copy of each message (by seq) wins, earlier
 *  pages already loaded stay. When more was said than one page holds, the gap can't be joined: the newest page alone. */
export function mergeRows(had: ChatMsgRow[], page: ChatMsgRow[], hadNext: number | null, pageNext: number | null): { rows: ChatMsgRow[]; next: number | null } {
  const first = page.length ? Math.min(...page.map((r) => r.seq)) : Infinity;
  const older = had.filter((r) => r.seq < first);
  // The page reaches the chat's start (nothing older is the server's), or doesn't overlap what was loaded (a gap).
  if (!older.length || pageNext === null || !had.some((r) => r.seq >= first)) return { rows: page, next: pageNext };
  return { rows: [...older, ...page], next: hadNext };
}

/** The jobs a chat's saved messages carry (a question's, or its answer's): a message this window shows by its job
 *  that the server already has is shown from the server, once. */
export const savedJobs = (rows: ChatMsgRow[]) => new Set(rows.map((r) => r.job).filter((j): j is string => !!j));

/** Drops from `typed` (what this window added) each message whose job the server already has, with the question said
 *  right before it; everything else (a send still going, Not sent, local cards) stays. */
export function withoutSaved<M>(typed: M[], jobOf: (m: M) => string | undefined, isYou: (m: M) => boolean, jobs: Set<string>): M[] {
  if (!jobs.size) return typed;
  const drop = new Set<number>();
  typed.forEach((m, i) => {
    const j = jobOf(m); if (!j || !jobs.has(j)) return;
    drop.add(i);
    for (let k = i - 1; k >= 0; k--) { if (drop.has(k)) continue; if (isYou(typed[k]!)) drop.add(k); break; }
  });
  return drop.size ? typed.filter((_, i) => !drop.has(i)) : typed;
}
