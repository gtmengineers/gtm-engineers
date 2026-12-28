"use client";
// The one way screens get data (A5; B7; B10; D15; D18):
//   useView(id, params)          a view or panel          → Page<summary, rows>
//   useThing(kind, id)           an item page             → Page<summary, rows>
//   useList(id, { cursor, … })   a table's page of rows   → Page<summary, rows> (PAGE rows, more by cursor)
//   useAction(name)              anything that changes something; the data side says which views changed
// One client cache (TanStack Query) keyed by id + params: coming back to a view is instant (cached data shows at
// once, then refreshes in the background), the same view is never fetched twice at once, nothing refetches on a
// timer, and a hidden tab doesn't refetch: changes that arrive while it's hidden refresh once when it's visible.
import { focusManager, QueryClient, QueryClientProvider, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState, type ReactNode } from "react";
import type { ActionName, ActionReq, ActionRes, ListContracts, ListId, ListQuery, Params, ThingContracts, ThingKind, ViewContracts, ViewId } from "@/contracts/shape";
import { adapter } from "./index";
import { dataLog, listKey, thingKey, viewKey, type Key } from "./adapter";
import { onLangChange } from "@/lib/i18n";

// A new language: everything the server said is asked for again, in that language.
onLangChange(() => { void client?.invalidateQueries(); });

let client: QueryClient | null = null;
function queryClient() {
  return (client ??= new QueryClient({
    defaultOptions: {
      queries: {
        staleTime: 30_000,          // fresh for 30 s: switching back and forth costs nothing
        gcTime: 10 * 60_000,        // kept 10 min for instant returns
        refetchOnWindowFocus: true, // the one catch-up refresh when the tab comes back (only stale views)
        refetchOnReconnect: true,
        refetchInterval: false,     // never poll (B7)
        refetchIntervalInBackground: false,
        retry: 1,
      },
    },
  }));
}

/** Wraps the app once (the kit frame does it). Loads the areas' data modules it's given before rendering, so the
 *  first frame already has data (demo) and pushes the data side's change signals into the cache. */
export function DataProvider({ areas = [], children, fallback = null }: { areas?: string[]; children: ReactNode; fallback?: ReactNode }) {
  const qc = queryClient();
  const [ready, setReady] = useState(() => !adapter.preload);
  const want = areas.join(",");
  useEffect(() => {
    let live = true;
    Promise.all((want ? want.split(",") : []).map((a) => adapter.preload?.(a))).then(() => { if (live) setReady(true); }, () => { if (live) setReady(true); });
    return () => { live = false; };
  }, [want]);
  useEffect(() => adapter.subscribe((key: Key) => {
    // A changed view refetches only if it's on screen and the tab is visible; otherwise it's marked stale and
    // refreshes when it's next shown (B10).
    const hidden = typeof document !== "undefined" && document.visibilityState === "hidden";
    dataLog().signalAt = performance.now(); // refetches from here are logged as caused by a signal
    void qc.invalidateQueries({ queryKey: key.length ? [...key] : undefined, refetchType: hidden ? "none" : "active" });
  }), [qc]);
  useEffect(() => { focusManager.setEventListener((onFocus) => { const f = () => onFocus(document.visibilityState === "visible"); document.addEventListener("visibilitychange", f); return () => document.removeEventListener("visibilitychange", f); }); }, []);
  return <QueryClientProvider client={qc}>{ready ? children : fallback}</QueryClientProvider>;
}

const seed = <T,>(key: Key) => adapter.peek?.(key) as T | undefined;

export type DataResult<T> = { data: T | undefined; loading: boolean; error: Error | null; refetch: () => void };
const out = <T,>(q: { data: T | undefined; isPending: boolean; error: Error | null; refetch: () => unknown }): DataResult<T> => ({ data: q.data, loading: q.isPending, error: q.error, refetch: () => { void q.refetch(); } });

export function useView<K extends ViewId>(id: K, params?: Params): DataResult<ViewContracts[K]> {
  const key = viewKey(id, params);
  return out(useQuery({ queryKey: key, queryFn: () => adapter.view(id, params), initialData: () => seed<ViewContracts[K]>(key), initialDataUpdatedAt: 0 }));
}
export function useThing<K extends ThingKind>(kind: K, id: string): DataResult<ThingContracts[K]> {
  const key = thingKey(kind, id);
  return out(useQuery({ queryKey: key, queryFn: () => adapter.thing(kind, id), initialData: () => seed<ThingContracts[K]>(key), initialDataUpdatedAt: 0 }));
}
export function useList<K extends ListId>(id: K, q?: ListQuery): DataResult<ListContracts[K]> {
  const key = listKey(id, q);
  return out(useQuery({ queryKey: key, queryFn: () => adapter.list(id, q), initialData: () => seed<ListContracts[K]>(key), initialDataUpdatedAt: 0 }));
}

/** Run an action: `const run = useAction("search.readCompetitors"); run.mutate({ ... })`. The data side signals what
 *  changed; the views on screen refresh. */
export function useAction<N extends ActionName>(name: N) {
  const qc = useQueryClient();
  const m = useMutation<ActionRes<N>, Error, ActionReq<N>>({ mutationFn: (req) => adapter.act(name, req) });
  return { run: (req: ActionReq<N>) => m.mutateAsync(req), pending: m.isPending, error: m.error, result: m.data, reset: m.reset, client: qc };
}

/** An action answered at once (demo only; see Adapter.actNow). */
export const runActionNow = <N extends ActionName>(name: N, req: ActionReq<N>): ActionRes<N> => { if (!adapter.actNow) throw new Error(`not wired: ${name} needs an answer in the same click`); return adapter.actNow(name, req); };
/** Run an action outside React (a registry's go() or a schedule's run). */
export const runAction = <N extends ActionName>(name: N, req: ActionReq<N>) => adapter.act(name, req);
/** Read a view outside React (a registry's count(), a router's answer): the cached copy or the adapter's peek. */
export function peekView<K extends ViewId>(id: K, params?: Params): ViewContracts[K] | undefined {
  const key = viewKey(id, params);
  return (queryClient().getQueryData(key) as ViewContracts[K] | undefined) ?? seed<ViewContracts[K]>(key);
}
/** Read a view again now, outside React: for a screen told by another answer that its copy is old. */
export const refreshView = (id: ViewId): void => { void client?.invalidateQueries({ queryKey: ["view", id] }); };
/** Make sure an area's data is ready outside React (registries that name things from the data at load). */
export const preloadArea = (area: string): Promise<void> => adapter.preload?.(area) ?? Promise.resolve();
