// demoAdapter: answers every contract from the demo data, one area module per agent, loaded only when that agent opens
//. The modules register their handlers (registry.ts) and own the demo state.
import type { Adapter, Key } from "../adapter";
import { bus, handlers, readyPromises } from "./registry";

const AREAS: Record<string, () => Promise<unknown>> = {
  frame: () => import("./frame"),
  search: () => import("./search"),
  abm: () => import("./abm"),
  outbound: () => import("./outbound"),
  linkedin: () => import("./linkedin"),
  newsletter: () => import("./newsletter"),
  creatives: () => import("./creatives"),
  pr: () => import("./pr"),
  ads: () => import("./ads"),
};
export const DEMO_AREAS = Object.keys(AREAS);
const loaded = new Set<string>();
const loading = new Map<string, Promise<void>>();
/** The area a key belongs to: "search.competitors" → search (frame and chief share the frame area). */
const areaOf = (id: string) => { const a = id.split(".")[0] ?? ""; return a === "chief" ? "frame" : a; };

function preload(area: string): Promise<void> {
  const a = area === "chief" ? "frame" : area;
  if (loaded.has(a) || !AREAS[a]) return Promise.resolve();
  if (!loading.has(a)) loading.set(a, AREAS[a]!().then(() => Promise.all(readyPromises)).then(() => { loaded.add(a); }));
  return loading.get(a)!;
}

function run(kind: keyof typeof handlers, id: string, arg: unknown): unknown {
  const fn = handlers[kind].get(id) as ((x: unknown) => unknown) | undefined;
  if (!fn) throw new Error(`demo: no ${kind.slice(0, -1)} handler for "${id}"`);
  return fn(arg);
}
const call = async <T,>(kind: keyof typeof handlers, id: string, arg: unknown, area = areaOf(id)): Promise<T> => { await preload(area); return run(kind, id, arg) as T; };

export const demoAdapter: Adapter = {
  name: "demo",
  view: (id, params) => call("views", id, params ?? {}),
  thing: (kind, id) => call("things", kind, id),
  list: (id, q) => call("lists", id, q ?? {}),
  act: (name, req) => call("actions", name, req),
  peek(key: Key) {
    const [kind, id, arg] = key as [string, string, unknown];
    const area = areaOf(id);
    if (!loaded.has(area)) return undefined;
    try {
      if (kind === "view") return run("views", id, arg ?? {});
      if (kind === "thing") return run("things", id, arg);
      if (kind === "list") return run("lists", id, arg ?? {});
    } catch { return undefined; }
    return undefined;
  },
  actNow: (name, req) => { if (!loaded.has(areaOf(name))) throw new Error(`demo: ${areaOf(name)} not loaded for ${name}`); return run("actions", name, req) as never; },
  preload,
  subscribe: (fn) => bus.subscribe(fn),
};

/** check:contracts and the endpoint list read every registered handler (all areas loaded). */
export async function loadAllDemo() { await Promise.all(DEMO_AREAS.map(preload)); return handlers; }
