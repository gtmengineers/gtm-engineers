// The LinkedIn / Newsletter / Creatives store itself: the starting state, the one shared copy of it, saving and
// listeners. Every other file in lib/gtm/ reads and writes the state through here (gtmNow, set, replaceState), so there
// is a single instance. Import direction: types ← state ← shared ← schedule ← brand / core / social / infographics /
// creatives / newsletter ← jobs ← hooks; lib/gtm.tsx puts them together.
import { isLive } from "../mode";
import { savingStopped } from "../state-sync";
import { demoTeam, demoViral, GTM_NAMES, whenDemoLoaded } from "../demo-lazy";
import type { Gtm } from "./types";

export const KEY = isLive() ? "gtm-agents-live-v1" : "gtm-agents-v1";
export const now = () => Date.now();
export const stamp = () => new Date().toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });
/** A history time as the person reads it: the server writes ISO (shown here in their own time zone); older lines and the
 *  browser's own are already words (UTC). */
export const atLabel = (at: string) => (/^\d{4}-\d{2}-\d{2}T/.test(at) ? new Date(at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) : at);
export const iso = (d: Date) => d.toISOString().slice(0, 10);
export const today = (g: Gtm) => { const d = new Date(); d.setDate(d.getDate() + g.dayOffset); return d; };
/** The next date for a weekday (1 = Monday) on or after a date. */
export { nextDay } from "./issue-date";

/** The starting state. `demo` adds the demo world (viral posts, the team, the demo names); live never has it. Before the
 *  demo data loads, demo mode builds it without them; nothing renders until the demo world replaces it (below). */
export const initial = (demo = !isLive()): Gtm => ({
  lastAgent: "social",
  social: {
    setup: "connect", accounts: { profile: { name: demo ? GTM_NAMES.founder : "You", connected: false }, page: { name: demo ? GTM_NAMES.company : "Company page", connected: false } },
    voice: { about: "", audience: "", tone: "", pillars: [] }, slots: [{ day: 2, time: "08:30", account: "profile" }, { day: 3, time: "10:00", account: "page" }, { day: 4, time: "08:30", account: "profile" }],
    weekApproved: false, posts: [], viral: demo ? demoViral() : [], saved: [], commentsDone: isLive() ? 0 : 6, topics: [], replies: {}, watch: { every: "daily", profiles: [], seen: {}, drafts: {} }, people: demo ? demoTeam() : [], infographics: [],
  },
  creatives: { brand: null, brandReading: false, products: [], items: [], campaigns: [], shoots: [] },
  newsletter: { setup: "connect", tool: null, cadence: "every 2 weeks", day: 2, time: "09:00", sections: "One lead piece, 2 short items, one call to action", fromName: demo ? GTM_NAMES.fromName : "", fromEmail: demo ? GTM_NAMES.fromEmail : "", draftOnly: false, issues: [], ideas: [], lists: [], active: "main" },
  firstRun: { stage: "idle", step: 0, creativeIds: [] },
  jobs: [], dayOffset: 0, seen: {},
});

// ---- the store (same shape as Search's) ---------------------------------------------------------------------------
let state: Gtm = initial(false);
/** The store as it is right now (for a handler that needs a record it just made). */
export const gtmNow = () => state;
/** Replace the whole state (loading, a reset, the server's copy). */
export const replaceState = (s: Gtm) => { state = s; };
let loaded = false;
export const gtmLoaded = () => loaded;
export const markLoaded = () => { loaded = true; };
const listeners = new Set<() => void>();
export const emit = () => { listeners.forEach((l) => l()); if (loaded && !savingStopped("gtm")) try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* private window */ } };
export const set = (fn: (g: Gtm) => void) => { const next = structuredClone(state); fn(next); state = next; emit(); };
export const subscribe = (l: () => void) => { listeners.add(l); return () => listeners.delete(l); };
let serverSnap = initial(false);
export const serverSnapshot = () => serverSnap;
// Demo: this file loads before the demo data does; the demo world goes in as soon as it's here, before anything renders.
whenDemoLoaded(() => { state = initial(); serverSnap = initial(); });
/** The current state, outside React (e.g. to open what an action just made). */
export const gtmSnapshot = () => state;

let brandPendingHere = false;   // a site read started in this tab and its brand hasn't landed yet
export const brandPending = () => brandPendingHere;
export const setBrandPending = (on: boolean) => { brandPendingHere = on; };
