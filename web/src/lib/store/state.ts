// The Search state and the tiny store that holds it. One store for the whole browser tab: every other part
// imports it from here, so module-level state stays a single instance.
import { isLive } from "../mode";
import { fixCasingDeep } from "../keyword-title";
import { cleanDemoPage } from "../demo-clean";
import { savingStopped, serverReady } from "../state-sync";
import { demoMembers } from "../demo-lazy";
import type { State } from "../types";

const KEY = isLive() ? "seo-live-v1" : "seo-demo-v2"; // bump when the saved shape changes, so old saves start fresh; live never reads the demo cache
const MAX_IN_FLIGHT = 2;
const now = () => Date.now();
const today = () => { const d = new Date(); d.setDate(d.getDate() + (store?.get().dayOffset ?? 0)); return d.toISOString().slice(0, 10); };
const addDays = (d: string, n: number) => { const x = new Date(d); x.setDate(x.getDate() + n); return x.toISOString().slice(0, 10); };
const stamp = () => new Date().toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });   // no seconds in Activity (QA2)
/** First Thursday on or after a date. */
const thursday = (d: string) => { const x = new Date(d); x.setDate(x.getDate() + ((4 - x.getDay() + 7) % 7)); return x.toISOString().slice(0, 10); };

export const initial = (): State => ({
  setup: "website", readingSite: false, context: null, proofSources: [], proof: [],
  connections: { searchConsole: false, claude: false, publish: null }, competitors: [], prompts: [], cadence: 4,
  discovery: "idle", discoveryStep: 0, candidates: [], keywordNotes: [], keywordRound: 1, pages: [], rules: [], paused: false, notifs: [], demoSpeed: true, pending: [], topics: [], kwStep: "map",
});

// ---- a tiny store ---------------------------------------------------------------------------------------------
type Listener = () => void;
function makeStore() {
  let state: State = initial();
  let loaded = false;
  const listeners = new Set<Listener>();
  const emit = () => { listeners.forEach((l) => l()); if (!loaded || savingStopped("search")) return; try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* private window */ } };
  return {
    get: () => state,
    isLoaded: () => loaded && serverReady("search"),
    load() {
      // Reading the save and the one-off fixes are kept apart (QA2: a copied profile came back empty). If a fix throws,
      // the saved state is kept as it was; if the save can't be read at all, it's copied aside before anything new is
      // written over it.
      let raw: string | null = null;
      try { raw = localStorage.getItem(KEY); } catch { /* private window */ }
      if (raw) {
        let parsed: State | null = null;
        try { parsed = { ...initial(), ...JSON.parse(raw) }; } catch { try { localStorage.setItem(`${KEY}:unreadable`, raw); } catch { /* full */ } }
        if (parsed) {
          state = parsed;
          try {
            if (!isLive() && state.pages) {
              // Demo saves from older builds: casing fixed, and a page's SV/KD match the same keyword's idea (one number per search).
              const byKw = new Map((state.candidates ?? []).map((c) => [c.keyword, c] as const));
              const site = state.context?.site ?? "";
              state = { ...state, pages: fixCasingDeep(state.pages).map((p) => { const c = byKw.get(p.keyword); return cleanDemoPage(c && (p.volume !== c.volume || p.kd !== c.kd) ? { ...p, volume: c.volume, kd: c.kd } : p, site); }) };
            }
          } catch { state = parsed; }
          try { if (state.context && !state.members) state = { ...state, members: isLive() ? [{ email: "you", role: "Owner", state: "active" }] : demoMembers() }; } catch { /* keep it */ }
        }
      }
      loaded = true;
      state = { ...state }; listeners.forEach((l) => l());   // a new snapshot, so screens re-render now that it's loaded
    },
    set(fn: (s: State) => void) { const next = structuredClone(state); fn(next); state = next; emit(); },
    /** Like set, but only commits when fn returns true (the timer runs every second). */
    maybe(fn: (s: State) => boolean) { const next = structuredClone(state); if (fn(next)) { state = next; emit(); } },
    reset() { state = initial(); emit(); },
    /** Live mode: the company's shared copy from the server replaces this browser's. */
    replace(doc: State) { state = { ...initial(), ...doc }; emit(); },
    /** The company's copy from the server's engine (Search through the data seam): it counts as loaded. */
    loadFromServer(doc: State) { state = { ...initial(), ...doc }; loaded = true; emit(); },
    subscribe(l: Listener) { listeners.add(l); return () => listeners.delete(l); },
    /** Re-render everyone (the server copy arrived and matched, so nothing was replaced). A new object, because React
     * only re-renders on a new snapshot: with the same one, a company with no saved copy yet (new, or just switched to)
     * stays blank on Home and setup.
     */
    touch() { state = { ...state }; listeners.forEach((l) => l()); },
  };
}
const store = makeStore();
export { store, MAX_IN_FLIGHT, now, today, addDays, stamp, thursday };
