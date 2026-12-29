"use client";
// What survives switching agents: agents switch by client-side navigation,
// so each page's chat mounts fresh; the draft in the prompt bar and the thread's scroll are kept here per agent.
// Drafts are also kept on this computer: a reload, a restart or switching company (which
// reloads the page) never loses words typed and not sent. Each is kept for the company and person signed in, so one
// company's draft never shows in another's box.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { useChatOwner } from "@/components/agent-frame/owner";

const drafts = new Map<string, string>();
const scrolls = new Map<string, number>();

const store = (k: string) => `gtm-draft:${k}`;
function readDraft(k: string): string {
  const had = drafts.get(k); if (had !== undefined) return had;
  try { return window.localStorage.getItem(store(k)) ?? ""; } catch { return ""; }
}
function writeDraft(k: string, v: string) {
  drafts.set(k, v);
  if (k.startsWith("-:")) return; // nobody known yet (or the demo): this tab only
  try { if (v) window.localStorage.setItem(store(k), v); else window.localStorage.removeItem(store(k)); } catch { /* private window: kept for this tab only */ }
}

/** The prompt bar's text for one agent (or a team chat, or its thread), kept while you visit others and across a
 *  reload or restart, for the company and person signed in. */
export function useDraft(scope: string): [string, (v: string) => void] {
  const owner = useChatOwner();
  const k = `${owner || "-"}:${scope}`;
  const [st, setSt] = useState(() => ({ k, v: typeof window === "undefined" ? "" : readDraft(k) }));
  // The session loaded (or another company or person signed in): their own draft.
  // Words typed while the session was still loading come along (into an empty box).
  useEffect(() => {
    setSt((p) => {
      if (p.k === k) return p;
      const kept = readDraft(k);
      if (kept || !p.v || !p.k.startsWith("-:")) return { k, v: kept };
      drafts.delete(p.k); writeDraft(k, p.v);
      return { k, v: p.v };
    });
  }, [k]);
  const set = useCallback((next: string) => { writeDraft(k, next); setSt({ k, v: next }); }, [k]);
  return [st.k === k ? st.v : readDraft(k), set];
}

/** Keeps a scroller's position per key (an agent's thread, the agent list). Restores before paint, and once more after
 *  the thread's own "scroll to the newest" settles, so coming back lands where you left. */
export function useKeptScroll(key: string, ref: RefObject<HTMLElement | null>) {
  useLayoutEffect(() => {
    const el = ref.current; if (!el) return;
    const at = scrolls.get(key);
    if (at !== undefined) el.scrollTop = at;
    const save = () => scrolls.set(key, el.scrollTop);
    el.addEventListener("scroll", save, { passive: true });
    return () => el.removeEventListener("scroll", save);
  }, [key, ref]);
  useEffect(() => {
    const at = scrolls.get(key); if (at === undefined) return;
    const t = setTimeout(() => { if (ref.current) ref.current.scrollTop = at; }, 420); // ui-timer: restore scroll after layout
    return () => clearTimeout(t);
  }, [key, ref]);
}

/** A chat follows what's being written while the person is at the bottom of it; scrolled up to read, it stays put.
 *  `sent`: how many messages this window added: one more brings them to the end. `chat`: another chat opens at its end. */
export function useFollow(ref: RefObject<HTMLElement | null>, sent: number, chat: string) {
  const atBottom = useRef(true);
  const was = useRef({ sent, chat });
  useEffect(() => {
    const more = sent > was.current.sent, other = chat !== was.current.chat;
    was.current = { sent, chat };
    if (!more && !other) return;
    const end = () => { atBottom.current = true; const el = ref.current; if (el) el.scrollTop = el.scrollHeight; };
    end();
    const again = setTimeout(end, 120); // ui-timer: once the message has laid out
    return () => clearTimeout(again);
  }, [ref, sent, chat]);
  useEffect(() => {
    const el = ref.current; if (!el) return;
    const on = () => { atBottom.current = el.scrollHeight - el.scrollTop - el.clientHeight < 140; };
    el.addEventListener("scroll", on, { passive: true });
    const size = new ResizeObserver(() => { if (atBottom.current) el.scrollTop = el.scrollHeight; });
    const watch = () => { size.disconnect(); size.observe(el); for (const c of el.children) size.observe(c); };
    watch();
    // The empty chat is replaced by the thread at the first message.
    const kids = new MutationObserver(watch); kids.observe(el, { childList: true });
    return () => { el.removeEventListener("scroll", on); size.disconnect(); kids.disconnect(); };
  }, [ref]);
}
