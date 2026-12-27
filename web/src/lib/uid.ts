/** A short random id for records made in the browser (pages, posts, drafts, notes). */
let source: (() => string) | null = null;
export const uid = () => (source ? source() : Math.random().toString(36).slice(2, 10));

/** Run `fn` with ids drawn from `seed` ("<seed>0", "<seed>1"…): the browser's quick copy of a Search step and the
 *  server's real run of it (same seed) make the same new ids, so the screen can use them at once. */
export function withSeed<T>(seed: string, fn: () => T): T {
  let n = 0; const prev = source;
  source = () => `${seed}${(n++).toString(36)}`;
  try { return fn(); } finally { source = prev; }
}
