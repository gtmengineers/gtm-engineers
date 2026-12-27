// The engine's steps as the app's helpers call them (`act` from "@/lib/store"). On its own this is the engine's `act`.
// When Search's workspace comes through the data seam (components/agent-search/workspace.tsx, live), the server's copy
// is the real one and replaces this tab's copy on every answer: a step run only here is wiped by the next answer. So
// with a forwarder set, each step runs here at once (for the screen) and is also sent to the server with the same seed
// (same new ids).: the site read's results (applySiteRead) were applied only in the tab, and the next
// answer from the server put the setup back on "Reading…" with no company.
import { act as engineAct } from "./act";
import { withSeed } from "../uid";

type Forward = (name: string, args: unknown[], seed: string) => void;
let forward: Forward | null = null;

/** Set by the seam while it's the source of truth; returns the undo. */
export function forwardSteps(f: Forward): () => void { forward = f; return () => { if (forward === f) forward = null; }; }

export const act = new Proxy(engineAct, {
  get(target, name: string) {
    const fn = (target as unknown as Record<string, unknown>)[name];
    if (typeof fn !== "function") return fn;
    return (...args: unknown[]) => {
      const f = forward;
      if (!f) return (fn as (...a: unknown[]) => unknown)(...args);
      const seed = Math.random().toString(36).slice(2, 10);
      let result: unknown;
      try { result = withSeed(seed, () => (fn as (...a: unknown[]) => unknown)(...args)); } catch { /* the server's run decides */ }
      f(name, args, seed);
      return result;
    };
  },
});
