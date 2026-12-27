// The ABM demo store itself: the starting state, the one shared copy of it, saving, listeners, and laying the demo over
// Outbound's records. Every other file in lib/abm/ reads and writes the state through here (abmSnapshot, set,
// replaceState), so there is a single instance. Import direction: types ← state ← helpers ← score ← guard ← ads ←
// pages ← programs ← todos ← jobs ← actions ← hooks; lib/abm.tsx puts them together.
import { isLive } from "../mode";
import { demoAbm, personFromRec } from "../demo-lazy";
import type { CompanyRec, PersonRec } from "../abm-demo";
import { OWNERS } from "../abm-kit";
import type { AbmState } from "./types";

const KEY = "gtm-abm-v2";
export const empty = (): AbmState => ({
  accounts: [], people: [], signals: [], plays: [], runs: [], drafts: [], tasks: [], pages: [], campaigns: [], visitors: [], programs: [], assets: [], jobs: [],
  tag: { siteKey: "", site: "", provider: null },
  settings: { tier1Max: 30, listMin: 20, listMax: 50, weeklyCap: 3, reentryDays: 30, threshold: 40, weights: { highIntent: 20, visit: 4, form: 30, ad: 8, email: 25, hiring: 10, funding: 12, job: 25 },
    owners: isLive() ? [] : OWNERS, guard: { customers: true, openDeals: true, competitors: true }, consentElsewhere: "on", linkedin: null, pageUrl: "", columns: ["tier", "stage", "score", "signal", "committee", "owner", "deal", "activity"] },
});

// Scores are read many times per render (table, funnel, trend); cache per state version.
export const scoreCache = new Map<string, number>();

// ---- the store -----------------------------------------------------------------------------------------------------
let state: AbmState = empty();
let loaded = false; let synced = false; let offline = false; let syncing: Promise<void> | null = null;
const listeners = new Set<() => void>();
export const emit = () => { scoreCache.clear(); listeners.forEach((l) => l()); if (loaded) try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* private window */ } };
export const set = (fn: (p: AbmState) => void) => { const next = structuredClone(state); fn(next); state = next; emit(); };
export const subscribe = (l: () => void) => { listeners.add(l); return () => listeners.delete(l); };
const serverSnap = empty();
export const serverSnapshot = () => serverSnap;
/** Replace the whole state (the tick's next copy). */
export const replaceState = (s: AbmState) => { state = s; };

/** The first screen to subscribe loads the saved state and reads Outbound's records (useAbm, lib/abm/hooks.ts). */
export function loadOnce() {
  if (!loaded) {
    loaded = true;
    try { const raw = localStorage.getItem(KEY); if (raw) { const j = JSON.parse(raw); const i = empty(); state = { ...i, ...j, programs: j.programs ?? [], assets: j.assets ?? [], tag: { ...i.tag, ...j.tag }, settings: { ...i.settings, ...j.settings } }; } } catch { /* ignore */ }
    state = { ...state };   // a new snapshot: screens re-render now that it's loaded
    emit();
    syncDemo();
  }
}
/** Back to the starting state, to be laid over Outbound's records again (abm.reset). */
export function resetState() { state = { ...empty(), seed: undefined }; synced = false; }
/** True once the demo has read Outbound's records (or found Outbound offline). */
export const abmLoaded = () => isLive() || synced;
export const abmOffline = () => offline;
export const abmSnapshot = () => state;

/** Read Outbound's records and lay the ABM demo over them (first time, or a fresh database), else refresh names and people. */
export function syncDemo(): Promise<void> {
  if (isLive()) return Promise.resolve();
  if (syncing) return syncing;
  syncing = (async () => {
    try {
      // Made-up lists only while the ABM sample is showing (the ABM flow's own key).
      let sample = false;
      try { const f = JSON.parse(localStorage.getItem("gtm-abm-flow-v1") ?? "null"); sample = !!f && (f.sample ?? !!f.setup?.done); } catch { /* private window */ }
      const r = await fetch(`/api/abm/demo${sample ? "" : "?seed=0"}`, { cache: "no-store" });
      const j = await r.json().catch(() => null) as { offline?: boolean; workspace: string; companies: CompanyRec[]; people: PersonRec[] } | null;
      if (!j || j.offline || !r.ok) { offline = true; synced = true; emit(); return; }
      offline = false;
      const byId = new Map(j.companies.map((c) => [c.id, c]));
      const fresh = state.seed !== j.workspace || !state.accounts.length || state.accounts.some((a) => a.tier && !byId.has(a.id) && !a.id.startsWith("v-"));
      if (fresh) state = { ...state, ...demoAbm(j.companies, j.people), jobs: [], seed: j.workspace };
      else {
        const next = structuredClone(state);
        for (const a of next.accounts) { const c = byId.get(a.id); if (c) Object.assign(a, { name: c.name, domain: c.domain, employees: c.employees ?? a.employees, country: c.country ?? a.country }); }
        const accByDomain = new Map(next.accounts.map((a) => [a.domain, a]));
        const have = new Map(next.people.map((x) => [x.id, x]));
        for (const pr of j.people) {
          const a = accByDomain.get(pr.domain); if (!a) continue;
          const cur = have.get(pr.id);
          if (cur) Object.assign(cur, { name: pr.name, title: pr.title, email: pr.email, emailStatus: pr.emailStatus ?? cur.emailStatus, dnc: pr.dnc || undefined, left: pr.left || cur.left });
          else next.people.push(personFromRec(pr, a.id));
        }
        state = next;
      }
      synced = true; emit();
    } catch { offline = true; synced = true; emit(); }
    finally { syncing = null; }
  })();
  return syncing;
}

export async function demoPost(body: Record<string, unknown>): Promise<any> {
  const r = await fetch("/api/abm/demo", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "That didn't work");
  return j;
}
