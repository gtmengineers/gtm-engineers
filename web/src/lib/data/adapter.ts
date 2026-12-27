// The seam between screens and data: one Adapter interface, chosen once in lib/data/index.ts.
// demoAdapter answers from the demo data today; apiAdapter (Phase B) calls the endpoints with the same types.
// Every call is logged (window.__gtmData.log) so check:perf can count requests and bytes per view.
import type { ActionName, ActionReq, ActionRes, ListContracts, ListId, ListQuery, Params, ThingContracts, ThingKind, ViewContracts, ViewId } from "@/contracts/shape";

export type Key = readonly unknown[];

export interface Adapter {
  name: "demo" | "api";
  view<K extends ViewId>(id: K, params?: Params): Promise<ViewContracts[K]>;
  thing<K extends ThingKind>(kind: K, id: string): Promise<ThingContracts[K]>;
  list<K extends ListId>(id: K, q?: ListQuery): Promise<ListContracts[K]>;
  act<N extends ActionName>(name: N, req: ActionReq<N>): Promise<ActionRes<N>>;
  /** An action answered at once, for screens that still need its result in the same click (Search's new ids).
   *  The demo can; the API adapter can't, so those screens must await `act` before Phase B (see the seam report). */
  actNow?<N extends ActionName>(name: N, req: ActionReq<N>): ActionRes<N>;
  /** The answer right now if the adapter already has it (demo: always, once the area is loaded). Lets cached and
   *  demo data show on the first frame, so returning to a view never shows a skeleton. */
  peek?(key: Key): unknown;
  /** Load what an area needs before its screens render (demo: that agent's data module). */
  preload?(area: string): Promise<void>;
  /** Changes pushed by the data side: "this key changed" (demo: after an action; Phase B: the live channel, B8). */
  subscribe(fn: (key: Key) => void): () => void;
}

export const viewKey = (id: string, params?: Params) => ["view", id, params ?? {}] as const;
export const thingKey = (kind: string, id: string) => ["thing", kind, id] as const;
export const listKey = (id: string, q?: ListQuery) => ["list", id, q ?? {}] as const;

/* ------------------------------------------------------------------ request log (for check:perf) */

/** `cause`: "signal" when the data side said it changed (a refetch), "open" when a screen asked for it. */
export type LogEntry = { kind: string; id: string; at: number; ms: number; bytes: number; url: string; cause: "open" | "signal" };
type DataGlobal = { log: LogEntry[]; adapter?: string; signalAt?: number };
export function dataLog(): DataGlobal {
  const w = (typeof window === "undefined" ? globalThis : window) as unknown as { __gtmData?: DataGlobal };
  return (w.__gtmData ??= { log: [] });
}
/** Wraps an adapter so each request is logged with its size and time. */
export function logged(a: Adapter): Adapter {
  const rec = async <T,>(kind: string, id: string, run: () => Promise<T>): Promise<T> => {
    const t = performance.now();
    const out = await run();
    let bytes = 0; try { bytes = JSON.stringify(out ?? null).length; } catch { /* functions in demo data */ }
    const g = dataLog();
    g.log.push({ kind, id, at: t, ms: performance.now() - t, bytes, url: typeof location === "undefined" ? "" : location.pathname + location.search, cause: g.signalAt !== undefined && t - g.signalAt < 50 ? "signal" : "open" });
    return out;
  };
  return {
    ...a,
    view: (id, params) => rec("view", id, () => a.view(id, params)),
    thing: (kind, id) => rec("thing", `${kind}/${id}`, () => a.thing(kind, id)),
    list: (id, q) => rec("list", id, () => a.list(id, q)),
    act: (name, req) => rec("action", name, () => a.act(name, req)),
    actNow: a.actNow ? (name, req) => { const t = performance.now(); const out = a.actNow!(name, req); dataLog().log.push({ kind: "action", id: name, at: t, ms: performance.now() - t, bytes: 0, url: typeof location === "undefined" ? "" : location.pathname + location.search, cause: "open" }); return out; } : undefined,
  };
}

/* ------------------------------------------------------------------ change bus (shared by both adapters) */

export function changeBus() {
  const subs = new Set<(key: Key) => void>();
  return {
    subscribe(fn: (key: Key) => void) { subs.add(fn); return () => { subs.delete(fn); }; },
    emit(key: Key) { subs.forEach((f) => f(key)); },
  };
}
