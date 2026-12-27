// Live mode's shared state. Each browser store (Search, the agents' store, Swipe files) loads the company's copy
// from the server when it starts and saves back, debounced, with optimistic versioning. localStorage is a fast cache
// only. Demo mode does nothing here: each browser keeps its own demo.
// A lost race (the menu bar panel, a teammate or a server job saved first) never drops this screen's edits: the newer
// copy and ours are merged (./merge3: both sides' changes kept; the same field changed on both sides keeps ours) and
// saved again.
import { isLive } from "./mode";
import { merge3 } from "./merge3";

type Key = "search" | "gtm" | "swipe";
type Hooks<T> = { key: Key; get: () => T; replace: (doc: T) => void; subscribe: (l: () => void) => () => void; onReady?: () => void };

// Pages wait for the company's copy before deciding anything (no flash of the app, no bounce back into
// onboarding), and leaving onboarding saves first.
const syncs = new Map<Key, { ready: () => boolean; flush: () => Promise<void> }>();
/** True once this store has the company's copy from the server (always true in demo). */
export const serverReady = (key: Key) => !isLive() || typeof window === "undefined" || !!syncs.get(key)?.ready();
/** A store whose company copy comes another way (Search's workspace through the data seam, served by the server's
 *  engine): it has the company's copy once that first arrives, and nothing is saved from this tab. */
export function markServerReady(key: Key): void { if (!syncs.has(key)) syncs.set(key, { ready: () => true, flush: async () => {} }); }
/** Save every store now and wait for it (capped at 4 s), e.g. before leaving onboarding. */
export async function flushState(): Promise<void> {
  if (!isLive()) return;
  await Promise.race([Promise.all([...syncs.values()].map((x) => x.flush())), new Promise((r) => setTimeout(r, 4000))]);
}
/** Company switch: after the pick changes, this page's copy belongs to the old company; never save it again. */
let stoppedAll = false;
const stoppedKeys = new Set<Key>();
/** No key: every store stops (a company switch). A key: only that store, e.g. Search once its copy comes through the data
 *  seam; the others keep saving. */
export function stopSaving(key?: Key): void { if (key) stoppedKeys.add(key); else stoppedAll = true; }
/** True after a company switch: the stores stop writing their browser copy too, so the next company never starts from it. */
export const savingStopped = (key?: Key) => stoppedAll || (!!key && stoppedKeys.has(key));

// A save the server didn't take (refused, or the server/network down) is never silent: the screen shows it until a
// save goes through (components/save-status.tsx). Unsaved changes stay on screen; a failure of the server or network
// retries by itself, a refusal (no access, too large) waits for the person.
export type SaveProblem = { key: Key; text: string; refused: boolean };
const problems = new Map<Key, SaveProblem>();
const problemListeners = new Set<() => void>();
const retries = new Map<Key, () => void>();
const discards = new Map<Key, () => void>();
let problemList: SaveProblem[] = [];
function setProblem(key: Key, p: SaveProblem | null) {
  const had = problems.get(key);
  if (!p && !had) return;
  if (p && had && had.text === p.text && had.refused === p.refused) return;
  if (p) problems.set(key, p); else problems.delete(key);
  problemList = [...problems.values()];
  problemListeners.forEach((l) => l());
}
/** Saves the server didn't take, one per store (a stable array between changes). */
export const saveProblems = (): SaveProblem[] => problemList;
export function onSaveProblems(l: () => void): () => void { problemListeners.add(l); return () => { problemListeners.delete(l); }; }
/** Try every failed save again now. */
export function retrySaves(): void { retries.forEach((r) => r()); }
/** A refused save: put the server's copy back on screen (this screen's unsaved changes are dropped). */
export function discardUnsaved(key: Key): void { discards.get(key)?.(); }

export function syncWithServer<T>({ key, get, replace, subscribe, onReady }: Hooks<T>): void {
  if (!isLive() || typeof window === "undefined") return;
  let version = 0; let ready = false; let timer: ReturnType<typeof setTimeout> | undefined; let saving = false; let again = false;
  let last = "";
  let base: unknown = null;   // the server's copy this screen last had: what a merge compares both sides against
  let company = "";   // the company this copy was loaded for: a save never lands in another one

  let signedOut = false;   // the sign-in page: the server refused to say what the company has

  let fails = 0; let retryTimer: ReturnType<typeof setTimeout> | undefined;
  const failed = (text: string, refused: boolean) => {
    fails++; setProblem(key, { key, text, refused });
    // The server or the network: try again by itself, slower each time (2 s … 60 s). A refusal waits for the person.
    clearTimeout(retryTimer);
    if (!refused) retryTimer = setTimeout(() => void save(), Math.min(60_000, 2000 * 2 ** Math.min(fails - 1, 5)));
  };
  const save = async () => {
    if (savingStopped(key)) return;
    if (saving) { again = true; return; }
    const doc = get(); const raw = JSON.stringify(doc);
    if (raw === last) { setProblem(key, null); return; }
    saving = true;
    try {
      // Opened signed out: nothing of the company's was ever here, so there's nothing to save. Look again first.
      if (signedOut) { await load(); return; }
      const r = await fetch("/api/state", { method: "PUT", headers: { "content-type": "application/json" }, body: JSON.stringify({ key, doc, version, company }) });
      const j = await r.json().catch(() => ({}));
      if (r.ok) { version = j.version; last = raw; base = JSON.parse(raw); fails = 0; clearTimeout(retryTimer); setProblem(key, null);
        // The server wrote down more than was sent (who a scheduled post goes out as): take it in.
        if (j.doc) { const merged = merge3(base as T, get(), j.doc as T); base = j.doc; last = JSON.stringify(j.doc); replace(merged); if (JSON.stringify(merged) !== last) again = true; } }
      else if (r.status === 409 && j.otherCompany) stoppedAll = true;   // the company was switched in another tab: stop
      else if (r.status === 409 && j.doc) {
        // Someone saved first: keep their changes and ours, then save the result (unless ours changed nothing new).
        const merged = merge3((base ?? {}) as T, get(), j.doc as T);
        version = j.version; base = j.doc; last = JSON.stringify(j.doc);
        replace(merged);
        if (JSON.stringify(merged) !== last) again = true;
      }
      else failed(typeof j.error === "string" && j.error ? j.error : "The app didn't save it", r.status === 403 || r.status === 413 || r.status === 400);
    } catch { failed("The app can't be reached", false); }
    finally { saving = false; if (again) { again = false; schedule(); } }
  };
  const schedule = () => { clearTimeout(timer); timer = setTimeout(save, 800); };
  retries.set(key, () => { fails = 0; void save(); });
  discards.set(key, () => { if (base == null) return; last = JSON.stringify(base); replace(structuredClone(base) as T); clearTimeout(retryTimer); fails = 0; setProblem(key, null); });
  const flush = async () => {
    clearTimeout(timer);
    for (let i = 0; i < 20 && ready && !savingStopped(key); i++) {
      if (saving) { await new Promise((r) => setTimeout(r, 100)); continue; }
      if (JSON.stringify(get()) === last) return;
      await save();
    }
  };
  syncs.set(key, { ready: () => ready, flush });

  const load = () => fetch(`/api/state?key=${key}`, { cache: "no-store" }).then((r) => { signedOut = r.status === 401; return r.ok ? r.json() : null; }).then((j) => {
    if (typeof j?.company === "string") company = j.company;
    if (j && j.doc) { version = j.version; last = JSON.stringify(j.doc); base = j.doc; replace(j.doc as T); }
    ready = true; onReady?.();
    if (!j?.doc && !signedOut) schedule();   // first person in this company: save what we have
  }).catch(() => { ready = true; onReady?.(); });
  void load();

  subscribe(() => { if (ready) schedule(); });
  // Leaving the page: keepalive lets the save finish after the page is gone (small docs; bigger ones rely on the debounce).
  window.addEventListener("pagehide", () => {
    if (!ready || signedOut || savingStopped(key)) return; clearTimeout(timer);
    const doc = get(); const raw = JSON.stringify(doc); if (raw === last) return;
    const body = JSON.stringify({ key, doc, version, company });
    if (body.length < 60_000) { try { void fetch("/api/state", { method: "PUT", headers: { "content-type": "application/json" }, body, keepalive: true }); return; } catch { /* fall through */ } }
    void save();
  });
}
