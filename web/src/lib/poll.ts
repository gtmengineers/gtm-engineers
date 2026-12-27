"use client";
// Background refreshes only while the tab is visible, catching up the moment it's shown again; and one shared copy of
// a URL's answer for a few seconds, so several parts of a page asking the same thing make one request, not several.
export function everyVisible(fn: () => void, ms: number): () => void {
  let last = Date.now();
  const run = () => { last = Date.now(); fn(); };
  const t = setInterval(() => { if (document.visibilityState === "visible") run(); }, ms);
  const vis = () => { if (document.visibilityState === "visible" && Date.now() - last > ms) run(); };
  document.addEventListener("visibilitychange", vis);
  return () => { clearInterval(t); document.removeEventListener("visibilitychange", vis); };
}

const shared = new Map<string, { at: number; p: Promise<any> }>();
/** GET `url` as JSON, sharing one request between callers for `ttl` ms. Rejects on a non-OK answer. */
export function sharedJson<T = any>(url: string, ttl = 15_000): Promise<T> {
  const hit = shared.get(url);
  if (hit && Date.now() - hit.at < ttl) return hit.p;
  const p = fetch(url, { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject(r.status)));
  shared.set(url, { at: Date.now(), p }); p.catch(() => shared.delete(url));
  return p;
}

/** Run `fn` now if the tab is visible, otherwise as soon as it's shown again (for self-rescheduling `setTimeout` poll
 *  loops: `setTimeout(() => whenVisible(load), 1500)`). Returns a cancel function. */
export function whenVisible(fn: () => void): () => void {
  if (document.visibilityState === "visible") { fn(); return () => {}; }
  const vis = () => { if (document.visibilityState !== "visible") return; document.removeEventListener("visibilitychange", vis); fn(); };
  document.addEventListener("visibilitychange", vis);
  return () => document.removeEventListener("visibilitychange", vis);
}

/**
 * A refresh that's fast while something is happening and slows down when nothing is.
 * - `fast` ms between runs while `busy()` is true (the screen's own "something is running" rule), and right after a
 *   change: when `fn` resolves to a value and that value differs from the last one, it counts as activity.
 * - When quiet, each wait doubles from `fast` up to `slow` (default a minute), and stays there.
 * - Only while the tab is visible; coming back to the tab runs it at once and starts fast again.
 * - Any click or key press on the page brings it back to `fast` (the next run comes `fast` ms later), so a screen
 *   reacts quickly to the person's own actions; `kick()` runs it right away.
 * Returns { stop, kick }.
 */
export function adaptivePoll(fn: () => unknown, o: { fast: number; slow?: number; busy?: () => boolean }): { stop: () => void; kick: () => void } {
  const slow = Math.max(o.fast, o.slow ?? 60_000);
  let wait = o.fast, timer: ReturnType<typeof setTimeout> | undefined, stopped = false, running = false, last: string | undefined;
  const plan = () => { clearTimeout(timer); if (!stopped) timer = setTimeout(tick, wait); };
  const tick = async () => {
    if (stopped) return;
    if (document.visibilityState !== "visible") { plan(); return; }   // checked again when the tab is shown
    if (running) { plan(); return; }
    running = true;
    let changed = false;
    try {
      const v = await fn();
      if (v !== undefined) { const k = safeKey(v); changed = last !== undefined && k !== last; last = k; }
    } catch { /* keep the cadence; the next run tries again */ }
    running = false;
    wait = o.busy?.() || changed ? o.fast : Math.min(slow, wait * 2);
    plan();
  };
  const kick = () => { wait = o.fast; clearTimeout(timer); void tick(); };
  const vis = () => { if (document.visibilityState === "visible") kick(); };
  const input = () => { if (wait > o.fast) { wait = o.fast; plan(); } };
  document.addEventListener("visibilitychange", vis);
  document.addEventListener("pointerdown", input, { passive: true });
  document.addEventListener("keydown", input, { passive: true });
  plan();
  return { stop: () => { stopped = true; clearTimeout(timer); document.removeEventListener("visibilitychange", vis); document.removeEventListener("pointerdown", input); document.removeEventListener("keydown", input); }, kick };
}
const safeKey = (v: unknown) => { try { return JSON.stringify(v); } catch { return String(Math.random()); } };
