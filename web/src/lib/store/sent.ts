// Steps still on their way to the server. Leaving the page cancels them, so a step followed by a page change (finishing
// set-up, then opening the workspace) waits for them first: finishing set-up was lost this way. A page
// sent to the site waits too: the server only publishes one it already has as approved.
const pending = new Set<Promise<unknown>>();
export function track(p: Promise<unknown>) { const q = p.catch(() => {}); pending.add(q); void q.finally(() => pending.delete(q)); }
/** Wait for every step sent so far (capped at 4 s). */
export function sentSteps(): Promise<void> {
  return Promise.race([Promise.all([...pending]).then(() => {}), new Promise<void>((r) => setTimeout(r, 4000))]);
}
