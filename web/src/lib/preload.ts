// Screens load like a desktop app's: every page's code is fetched once, quietly, right after the first screen shows
// (it's all on this computer), and a page whose code is in renders at once on a click: no "Loading…", no blank flash.
// React.lazy can't do that: even with the file already fetched, its first render waits a tick and shows the fallback.
import { createElement, use, type ComponentType } from "react";

type Mod<P> = { default: ComponentType<P> };
/** Which screens share a document: the agent screens (their own CSS, app/agent/**), the older app screens, and pages
 *  that stand alone (sign-in, shared links). Only the open world's code is fetched ahead, so no screen's styles land
 *  in a document they were never meant for (the agent screens are left with a full page load). */
export type World = "agent" | "app" | "alone";
const warm: Record<World, (() => Promise<unknown>)[]> = { agent: [], app: [], alone: [] };

/** A lazily loaded component that renders synchronously once its code is in. */
export function preloadable<P extends object>(load: () => Promise<Mod<P>>, world: World = "agent"): ComponentType<P> & { preload: () => Promise<unknown> } {
  let mod: Mod<P> | undefined;
  let pending: Promise<Mod<P>> | undefined;
  const get = () => (pending ??= load().then((m) => (mod = m), (e) => { pending = undefined; throw e; }));
  function Preloaded(props: P) {
    const m = mod ?? use(get());
    return createElement(m.default, props);
  }
  const preload = () => get().catch(() => undefined);
  warm[world].push(preload);
  return Object.assign(Preloaded, { preload });
}

export const worldOf = (path: string): World => (/^\/agent(\/|$)/.test(path) ? "agent" : /^\/(auth|share)(\/|$)/.test(path) ? "alone" : "app");

const started = new Set<World>();
/** Fetch the screens of the world `path` is in, in the background, a few at a time, when the browser is idle. Once
 *  per world per page load (signing in moves from a standalone page into the agent screens without a reload). */
export function preloadScreens(path: string) {
  const world = worldOf(path);
  if (world === "alone" || started.has(world) || typeof window === "undefined") return;
  started.add(world);
  // Read from the live list: a screen's own lazily loaded parts (next/dynamic) join it as that screen's code arrives.
  const queue = warm[world];
  let at = 0;
  const idle = (f: () => void) => ("requestIdleCallback" in window ? window.requestIdleCallback(f, { timeout: 500 }) : setTimeout(f, 30));
  const next = () => {
    const batch = queue.slice(at, at + 6);
    at += batch.length;
    if (!batch.length) return;
    void Promise.all(batch.map((p) => p())).then(() => idle(next));
  };
  idle(next);
}
