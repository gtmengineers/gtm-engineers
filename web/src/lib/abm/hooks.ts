// useAbm: subscribes a screen to the store; the first one loads the saved state, reads Outbound's records and starts the tick.
import { useEffect, useSyncExternalStore } from "react";
import { isLive } from "../mode";
import { abmSnapshot, loadOnce, serverSnapshot, subscribe } from "./state";
import { tick } from "./jobs";
import type { AbmState } from "./types";

let ticking = false;

export function useAbm(): AbmState {
  const p = useSyncExternalStore(subscribe, () => abmSnapshot(), () => serverSnapshot());
  useEffect(() => {
    if (isLive()) return;
    loadOnce();
    if (!ticking) { ticking = true; setInterval(tick, 400); } // local-only: demo job queue, no network
  }, []);
  return p;
}
