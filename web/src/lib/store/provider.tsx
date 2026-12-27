"use client";
// React glue: the provider runs the engine tick and the live poller; hooks read the store.
import { createContext, useContext, useEffect, useMemo, useRef, useSyncExternalStore, type ReactNode } from "react";
import { everyVisible } from "../poll";
import { isLive } from "../mode";
import { syncWithServer } from "../state-sync";
import type { State } from "../types";
import { initial, store } from "./state";
import { current, openAmber, openRed } from "./page-kit";
import { engineTick } from "./engine";
import { pollLive } from "./live-jobs";
import { act } from "./act";

// ---- React glue -----------------------------------------------------------------------------------------------
const Ctx = createContext<State | null>(null);
const SERVER_SNAPSHOT = initial();
/** The new app's Search reads its state through the data seam (components/agent-search/workspace.tsx provides it). */
export const StoreContext = Ctx;
export const emptyState = () => SERVER_SNAPSHOT;
// The agent screens outside Search load the workspace only when something on them reads it (agent-search/workspace.tsx).
let needed = false; const needSubs = new Set<() => void>();
export function needWorkspace() { if (needed) return; needed = true; needSubs.forEach((f) => f()); }
export const useWorkspaceNeeded = () => useSyncExternalStore((f) => { needSubs.add(f); return () => { needSubs.delete(f); }; }, () => needed, () => false);
const serverSnapshot = () => SERVER_SNAPSHOT;
export function StoreProvider({ children }: { children: ReactNode }) {
  const state = useSyncExternalStore(store.subscribe, store.get, serverSnapshot);
  const loaded = useRef(false);
  useEffect(() => { if (!loaded.current) { loaded.current = true; store.load(); syncWithServer({ key: "search", get: store.get, replace: store.replace, subscribe: store.subscribe, onReady: store.touch }); } const t = setInterval(engineTick, 400); // local-only: demo engine, no network
    // Live: check on Search jobs every 4 seconds, never two checks at once.
    let busy = false; const stopPoll = isLive() ? everyVisible(() => { if (busy) return; busy = true; void pollLive().finally(() => { busy = false; }); }, 4000) : undefined;
    return () => { clearInterval(t); stopPoll?.(); }; }, []);
  return <Ctx.Provider value={state}>{children}</Ctx.Provider>;
}
/** False until the saved demo state has been read from this browser (so nothing redirects too early). */
export function useLoaded(): boolean { useStore(); return store.isLoaded(); }
/** Never throws: a part of Search shown somewhere else asks for the workspace (needWorkspace) and has an empty one until
 *  it arrives (useLoaded() says when). It used to throw, which took the whole page down. */
export function useStore(): State { const s = useContext(Ctx); useEffect(needWorkspace, []); return s ?? SERVER_SNAPSHOT; }
/** First visit or return to a landing. Reads the last visit once (so "since you were away" stays stable for this
 * view), then records this one; `?intro=1` shows the first visit again. Watch passes record=false: it only moves
 * on "Mark seen".
 */
export function useVisit(section: "home" | "search" | "watch" | "watchIntro", record = true): { first: boolean; since?: number; ready: boolean } {
  const s = useStore(); const ref = useRef<{ first: boolean; since?: number } | null>(null); const marked = useRef(false);
  const ready = store.isLoaded();  // saved state loads after the first render; decide only once it's in
  const forced = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("intro") === "1";
  const read = () => ({ first: forced || !s.seen?.[section], since: forced ? undefined : s.seen?.[section] });
  if (ready && ref.current === null) ref.current = read();
  useEffect(() => { if (ready && record && !forced && !marked.current) { marked.current = true; act.markSeen(section); } }, [ready, section, record, forced]);
  if (!ready) return { first: false, ready };
  return { ...(record ? ref.current! : read()), ready };
}
export function usePage(id: string) { const s = useStore(); return useMemo(() => s.pages.find((p) => p.id === id), [s, id]); }
export const helpers = { openRed, openAmber, current, state: () => store.get() };
