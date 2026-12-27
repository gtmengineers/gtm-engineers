// Three-way merge of a shared workspace document (lib/state-sync.ts). When a save loses the race (someone else saved
// first: a teammate, or a server job such as a post going out), we have three copies: `base` (what this browser last
// got from the server), `mine` (what's on this screen now) and `theirs` (the server's newer copy). Both sides' changes
// are kept: a field only one side changed takes that side's value; a field both changed takes mine (the person
// typing now). Lists of items with a key (id, domain, email, v, url) merge item by item: items either side added
// stay, items either side removed go, items both changed merge field by field. Lists of plain values merge as sets.

type J = unknown;
type Obj = Record<string, J>;

const isObj = (v: J): v is Obj => typeof v === "object" && v !== null && !Array.isArray(v);

export function same(a: J, b: J): boolean {
  if (a === b) return true;
  if (Array.isArray(a)) return Array.isArray(b) && a.length === b.length && a.every((x, i) => same(x, b[i]));
  if (isObj(a)) {
    if (!isObj(b)) return false;
    const ka = Object.keys(a).filter((k) => a[k] !== undefined), kb = Object.keys(b).filter((k) => b[k] !== undefined);
    return ka.length === kb.length && ka.every((k) => same(a[k], b[k]));
  }
  return false;
}

export function merge3<T>(base: T, mine: T, theirs: T): T {
  return merge(base, mine, theirs) as T;
}

function merge(base: J, mine: J, theirs: J): J {
  if (same(mine, base)) return theirs;        // only they changed it (or nobody did)
  if (same(theirs, base) || same(mine, theirs)) return mine;   // only I changed it, or we agree
  if (isObj(mine) && isObj(theirs)) return mergeObj(isObj(base) ? base : {}, mine, theirs);
  if (Array.isArray(mine) && Array.isArray(theirs)) return mergeList(Array.isArray(base) ? base : [], mine, theirs);
  return mine;                                // both changed one value: the person typing now wins
}

function mergeObj(base: Obj, mine: Obj, theirs: Obj): Obj {
  const out: Obj = {};
  for (const k of new Set([...Object.keys(theirs), ...Object.keys(mine), ...Object.keys(base)])) {
    const v = merge(base[k], mine[k], theirs[k]);
    if (v !== undefined) out[k] = v;
  }
  return out;
}

const KEYS = ["id", "domain", "email", "v", "url"] as const;

/** The field that names each item in all three lists (present on every item, no repeats), if there is one. */
function keyOf(...lists: J[][]): string | null {
  const items = lists.flat();
  if (!items.length || !items.every(isObj)) return null;
  for (const k of KEYS) {
    if (!items.every((x) => typeof (x as Obj)[k] === "string" || typeof (x as Obj)[k] === "number")) continue;
    if (lists.every((l) => new Set(l.map((x) => (x as Obj)[k])).size === l.length)) return k;
  }
  return null;
}

function mergeList(base: J[], mine: J[], theirs: J[]): J[] {
  const key = keyOf(base, mine, theirs);
  if (key) {
    const id = (x: J) => (x as Obj)[key] as string | number;
    const b = new Map(base.map((x) => [id(x), x])), m = new Map(mine.map((x) => [id(x), x])), t = new Map(theirs.map((x) => [id(x), x]));
    const out: J[] = [];
    // Their order first (with my edits merged in), then what I added, in my order.
    for (const x of theirs) {
      const k = id(x);
      if (!m.has(k)) { if (b.has(k) && same(b.get(k), x)) continue; out.push(x); continue; }   // I removed it (and they didn't change it)
      out.push(b.has(k) ? merge(b.get(k), m.get(k), x) : m.get(k));
    }
    for (const x of mine) {
      const k = id(x);
      if (t.has(k)) continue;
      if (b.has(k) && same(b.get(k), x)) continue;    // they removed it and I didn't touch it
      out.push(x);                                    // I added it, or changed something they removed: keep my work
    }
    return out;
  }
  if ([...base, ...mine, ...theirs].every((x) => !isObj(x) && !Array.isArray(x))) {
    // Plain values (tags, keywords): theirs, minus what I removed, plus what I added.
    const removed = base.filter((x) => !mine.some((y) => y === x));
    const out = theirs.filter((x) => !removed.some((y) => y === x));
    for (const x of mine) if (!base.some((y) => y === x) && !out.some((y) => y === x)) out.push(x);
    return out;
  }
  return mine;
}
