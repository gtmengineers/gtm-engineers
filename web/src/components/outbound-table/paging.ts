// Big tables come from the server in pages of up to 500 rows. A refresh reads back as many rows as are loaded (it used
// to read the first 500 only, so rows past them vanished on the next refresh), and an export reads every matching
// row or fails saying how far it got (it used to stop at 50,000, or at a failed page, and still say Downloaded).
export type Got<V> = V | null;
type Rows = { rows: { id: string }[] };

/** The first `depth` rows, in pages: the first page's view with every page's rows. Null if any page fails (the screen
 *  keeps what it has rather than dropping rows). */
export async function reloadDepth<V extends Rows>(get: (offset: number, limit: number) => Promise<Got<V>>, depth: number, size = 500): Promise<V | null> {
  const first = await get(0, Math.min(size, depth));
  if (!first) return null;
  const rows = [...first.rows]; const seen = new Set(rows.map((r) => r.id));
  let more = first.rows.length >= Math.min(size, depth);
  while (more && rows.length < depth) {
    const want = Math.min(size, depth - rows.length);
    const p = await get(rows.length, want);
    if (!p) return null;
    for (const r of p.rows) if (!seen.has(r.id)) { seen.add(r.id); rows.push(r); }
    more = p.rows.length >= want;
  }
  return { ...first, rows } as V;
}

export class PartialExport extends Error {
  constructor(public got: number, public total: number) { super(`Stopped at ${got.toLocaleString("en-US")} of ${total.toLocaleString("en-US")} rows`); }
}

/** Every matching row, page by page (each page tried twice). Throws PartialExport when a page can't be read. */
export async function fetchAllRows<R extends { id: string }>(get: (offset: number, limit: number) => Promise<Got<{ rows: R[] }>>, total: number, size = 500): Promise<R[]> {
  const all: R[] = []; const seen = new Set<string>();
  for (let off = 0; off < total;) {
    const p = (await get(off, size)) ?? (await get(off, size));
    if (!p) throw new PartialExport(all.length, total);
    for (const r of p.rows) if (!seen.has(r.id)) { seen.add(r.id); all.push(r); }
    if (p.rows.length < size) break;
    off += p.rows.length;
  }
  return all;
}
