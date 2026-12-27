"use client";
// Search's workspace through the data seam: the state its chat, setup, plan board, page review and publishing read
// comes from the view "search.workspace" (useView), and every step they run goes through the action "search.act".
// Demo: the engine runs on the data side in this tab (lib/data/demo/search.ts). Live (Phase B): the engine runs on the
// server (pipeline/b/search-engine.ts); this tab keeps a copy of the workspace, runs each step on it at once (same new
// ids as the server's run: the step's seed) so the screen moves in the same click, and the server's answer replaces
// the copy when it arrives (live channel). Pages come light; the ones open on screen come whole (?full=). No timers.
import { useEffect, useSyncExternalStore, type ReactNode } from "react";
import { useSearchParams } from "next/navigation";
import { emptyState, StoreContext, useWorkspaceNeeded } from "@/lib/store/provider";
import { act as engineAct } from "@/lib/store/act";
import { store as engineStore } from "@/lib/store/state";
import { forwardSteps } from "@/lib/store/forward";
import { sentSteps, track } from "@/lib/store/sent";
import { markServerReady, stopSaving } from "@/lib/state-sync";
import { withSeed } from "@/lib/uid";
import { isLive } from "@/lib/data/api";
import { runAction, runActionNow, useView } from "@/lib/data/hooks";

const LIVE = isLive("search.workspace");
const noop = () => () => {};

/** The company's workspace, kept as this tab's copy (undefined until it arrives). */
function useWorkspaceView() {
  const sp = useSearchParams();
  const open = (sp?.get("open") ?? "").split(",").filter((x) => x.startsWith("page:")).map((x) => x.slice(5)).slice(0, 4);
  const view = useView("search.workspace", LIVE && open.length ? { full: open.join(",") } : undefined).data;
  // Live: the server's answer becomes this tab's copy (never saved in the browser).
  // It counts as loaded (store.isLoaded(): screens leave their loading face), with no browser save to wait for.
  useEffect(() => { if (LIVE && view) { stopSaving("search"); markServerReady("search"); engineStore.loadFromServer(view.summary); } }, [view]);
  // Live: steps the app's helpers run (the site read, connections, publishing checks) go to the server too.
  useEffect(() => (LIVE ? forwardSteps((name, args, seed) => track(runAction("search.act", { name, args, seed }))) : undefined), []);
  return view;
}

/** Provides the workspace to Search's screens (they keep reading it with useStore()). */
export function SearchWorkspace({ children }: { children: ReactNode }) {
  const view = useWorkspaceView();
  const copy = useSyncExternalStore(LIVE ? engineStore.subscribe : noop, engineStore.get, engineStore.get);
  const state = LIVE ? (view ? copy : emptyState()) : view?.summary ?? emptyState();
  return <StoreContext.Provider value={state}>{children}</StoreContext.Provider>;
}

/** Every other agent: the workspace is loaded once something on the screen reads it (a price's country, "Used N facts",
 *  a Search result opened from another chat, the checks on a post). Nothing read, nothing loaded. */
export function WorkspaceWhenNeeded({ children }: { children: ReactNode }) {
  const needed = useWorkspaceNeeded();
  const copy = useSyncExternalStore(engineStore.subscribe, engineStore.get, emptyState);
  return <StoreContext.Provider value={copy}>{needed && <LoadWorkspace />}{children}</StoreContext.Provider>;
}
function LoadWorkspace() { useWorkspaceView(); return null; }

/** Search's steps, run through the adapter ("search.act"). Same names and arguments as before, answered in the same
 *  click: the demo runs them on the data side; live runs them on this tab's copy and on the server with one seed. */
export const act = new Proxy({} as typeof engineAct, {
  get: (_t, name: string) => (...args: unknown[]) => {
    if (!LIVE) return runActionNow("search.act", { name, args }).result;
    const seed = Math.random().toString(36).slice(2, 10);
    let result: unknown;
    try { result = withSeed(seed, () => (engineAct as unknown as Record<string, (...a: unknown[]) => unknown>)[name]!(...args)); } catch { /* the server's run decides */ }
    track(runAction("search.act", { name, args, seed }));
    return result;
  },
});

export { sentSteps };
