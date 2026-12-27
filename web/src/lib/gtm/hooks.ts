// useGtm: subscribes a screen to the store; the first one loads the saved state, syncs with the server and starts the tick.
import { useEffect, useSyncExternalStore } from "react";
import { needWorkspace } from "../store/provider";
import { isLive } from "../mode";
import { syncWithServer } from "../state-sync";
import { demoViral } from "../demo-lazy";
import { emit, gtmLoaded, gtmNow, initial, KEY, markLoaded, replaceState, serverSnapshot, subscribe } from "./state";
import { brandFromSearch } from "./brand";
import { tick } from "./jobs";
import type { Gtm } from "./types";

let ticking = false;

export function useGtm(): Gtm {
  const g = useSyncExternalStore(subscribe, () => gtmNow(), () => serverSnapshot());
  useEffect(() => {
    needWorkspace();   // the checks on a post or an issue read the competitors and proof (shared.ts)
    if (!gtmLoaded()) { markLoaded(); try { const raw = localStorage.getItem(KEY); if (raw) { const j = JSON.parse(raw); const i = initial(); const s: Gtm = { ...i, ...j, social: { ...i.social, ...j.social }, newsletter: { ...i.newsletter, ...j.newsletter }, creatives: { ...i.creatives, ...j.creatives } }; replaceState(s); if (!isLive() && !s.social.viral[0]?.followers) s.social.viral = demoViral(); } } catch { /* ignore */ } replaceState({ ...gtmNow() }); brandFromSearch(); emit(); syncWithServer({ key: "gtm", get: () => gtmNow(), replace: (doc: Gtm) => { const i = initial(); replaceState({ ...i, ...doc, social: { ...i.social, ...doc.social }, newsletter: { ...i.newsletter, ...doc.newsletter }, creatives: { ...i.creatives, ...doc.creatives } }); emit(); }, subscribe }); }
    if (!ticking) { ticking = true; setInterval(tick, 400); } // local-only: demo job queue, no network
  }, []);
  return g;
}
