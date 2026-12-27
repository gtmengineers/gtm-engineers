// Imports into Swipe files. Instagram has no API for saved posts, so the clean way is Instagram's own export:
// Accounts Center → Download your information → Saved, JSON. The user uploads the ZIP (or the JSON files) and it's read
// here, in the browser: no scraping, no logins, nothing sent anywhere. X bookmarks come from the official API (server
// routes under /api/imports/x); without keys the demo stands in.
//
// Untrusted input: size-capped, structure-checked, parsed with JSON.parse only (never eval), links kept only when they
// point at instagram.com posts, text trimmed. Media isn't downloaded; each item links back to Instagram.

export const IG_MAX_BYTES = 50 * 1024 * 1024;
const IG_MAX_ITEMS = 20_000;
export type IgItem = { url: string; author: string; at: number; collection?: string; kind: "post" | "reel" };

/** An instagram.com post / reel link, normalized, or "" if it isn't one. */
export function igPostUrl(v: unknown): { url: string; kind: "post" | "reel" } | null {
  let u: URL; try { u = new URL(String(v ?? "")); } catch { return null; }
  if (u.protocol !== "https:" && u.protocol !== "http:") return null;
  if (!/(^|\.)instagram\.com$/i.test(u.hostname)) return null;
  const m = u.pathname.match(/^\/(?:[\w.]+\/)?(p|reel|reels|tv)\/([\w-]{5,40})/);
  if (!m) return null;
  const kind = m[1] === "p" ? "post" : "reel";
  return { url: `https://www.instagram.com/${kind === "post" ? "p" : "reel"}/${m[2]}/`, kind };
}
const txt = (v: unknown, max = 120) => String(v ?? "").replace(/[\u0000-\u001F\u007F]/g, "").trim().slice(0, max);
const ts = (v: unknown) => { const n = Number(v); return Number.isFinite(n) && n > 0 ? (n < 1e12 ? n * 1000 : n) : 0; };

type Entry = { title?: unknown; string_map_data?: Record<string, { href?: unknown; value?: unknown; timestamp?: unknown }>; label_values?: { label?: unknown; value?: unknown; href?: unknown; timestamp_value?: unknown }[]; timestamp?: unknown };

/** The fields of one export entry, whichever of Meta's two layouts it uses (string_map_data or label_values). */
function fields(e: Entry) {
  let href: unknown, name: unknown, at: unknown = e.timestamp;
  for (const [k, v] of Object.entries(e.string_map_data ?? {})) {
    if (v?.href) href = v.href;
    if (/name/i.test(k) && v?.value) name = v.value;
    if (v?.timestamp) at = v.timestamp;
  }
  for (const lv of e.label_values ?? []) {
    if (lv?.href) href = lv.href;
    if (/name|user|owner/i.test(String(lv?.label ?? "")) && lv?.value) name = lv.value;
    if (lv?.timestamp_value) at = lv.timestamp_value;
  }
  return { href, name, at };
}
const entriesOf = (json: unknown): Entry[] => {
  if (Array.isArray(json)) return json as Entry[];
  if (json && typeof json === "object") { const arr = Object.values(json as Record<string, unknown>).find(Array.isArray); return (arr ?? []) as Entry[]; }
  return [];
};

/** saved_posts.json: every saved post, no collection. */
export function parseSavedPosts(json: unknown): IgItem[] {
  const out: IgItem[] = [];
  for (const e of entriesOf(json).slice(0, IG_MAX_ITEMS)) {
    if (!e || typeof e !== "object") continue;
    const f = fields(e); const p = igPostUrl(f.href); if (!p) continue;
    out.push({ url: p.url, kind: p.kind, author: txt(e.title ?? f.name), at: ts(f.at) });
  }
  return out;
}

/** saved_collections.json: a header entry per collection (a name, no post link), then that collection's posts. */
export function parseCollections(json: unknown): IgItem[] {
  const out: IgItem[] = []; let current = "";
  for (const e of entriesOf(json).slice(0, IG_MAX_ITEMS)) {
    if (!e || typeof e !== "object") continue;
    const f = fields(e); const p = igPostUrl(f.href);
    if (!p) { if (f.name) current = txt(f.name, 60); continue; }
    out.push({ url: p.url, kind: p.kind, author: txt(f.name ?? e.title), at: ts(f.at), collection: current || undefined });
  }
  return out;
}

/** Merges both files: collections win (they carry the folder), saved posts fill in the rest; deduped by post URL. */
export function mergeIg(posts: IgItem[], inCollections: IgItem[]): IgItem[] {
  const m = new Map<string, IgItem>();
  for (const i of posts) m.set(i.url, i);
  for (const i of inCollections) m.set(i.url, { ...m.get(i.url), ...i, author: i.author || m.get(i.url)?.author || "" });
  return [...m.values()];
}

/** Reads the files the user picked: the export ZIP, or the JSON files from inside it. */
export async function readInstagramExport(files: File[]): Promise<{ items: IgItem[]; found: string[] }> {
  let posts: unknown, cols: unknown; const found: string[] = [];
  for (const f of files) {
    if (f.size > IG_MAX_BYTES) throw new Error("That file is over 50 MB. Export only “Saved” from Instagram.");
    if (/\.zip$/i.test(f.name) || f.type.includes("zip")) {
      const entries = await unzip(new Uint8Array(await f.arrayBuffer()), /(^|\/)(saved_posts|saved_collections)\.json$/i);
      for (const [name, text] of entries) { const j = safeJson(text); if (/saved_posts/i.test(name)) posts = j; else cols = j; found.push(name.split("/").pop()!); }
    } else if (/\.json$/i.test(f.name)) {
      const j = safeJson(await f.text());
      if (/collection/i.test(f.name)) cols = j; else posts = j;
      found.push(f.name);
    }
  }
  if (posts === undefined && cols === undefined) throw new Error("No saved posts found. Pick the ZIP from Instagram, or saved_posts.json / saved_collections.json.");
  return { items: mergeIg(posts ? parseSavedPosts(posts) : [], cols ? parseCollections(cols) : []), found };
}
function safeJson(text: string): unknown {
  try { return JSON.parse(text); } catch { throw new Error("That file isn't readable JSON. Choose JSON (not HTML) when you export."); }
}

/** A small ZIP reader (stored and deflate entries) using the browser's DecompressionStream: no library, no eval. */
async function unzip(buf: Uint8Array, want: RegExp): Promise<[string, string][]> {
  const v = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  let eocd = -1;
  for (let i = buf.length - 22; i >= Math.max(0, buf.length - 65_557); i--) if (v.getUint32(i, true) === 0x06054b50) { eocd = i; break; }
  if (eocd < 0) throw new Error("That ZIP looks damaged. Download it again from Instagram.");
  const count = v.getUint16(eocd + 10, true); let p = v.getUint32(eocd + 16, true);
  const out: [string, string][] = []; const dec = new TextDecoder();
  for (let n = 0; n < count && p + 46 <= buf.length; n++) {
    if (v.getUint32(p, true) !== 0x02014b50) break;
    const method = v.getUint16(p + 10, true), size = v.getUint32(p + 20, true), nameLen = v.getUint16(p + 28, true);
    const extraLen = v.getUint16(p + 30, true), commentLen = v.getUint16(p + 32, true), local = v.getUint32(p + 42, true);
    const name = dec.decode(buf.subarray(p + 46, p + 46 + nameLen));
    p += 46 + nameLen + extraLen + commentLen;
    if (!want.test(name) || name.includes("..")) continue;
    const start = local + 30 + v.getUint16(local + 26, true) + v.getUint16(local + 28, true);
    const data = buf.subarray(start, start + size);
    if (method === 0) out.push([name, dec.decode(data)]);
    else if (method === 8) {
      const stream = new Blob([data.slice()]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
      out.push([name, await new Response(stream).text()]);
    }
  }
  return out;
}

/** Demo stand-in for the X import when the server has no X keys: realistic bookmarks for Fernway's world. */
export function demoXBookmarks(): { id: string; text: string; url: string; author: string; handle: string; at: string }[] {
  const raw: [string, string, string][] = [
    ["Sahil Lavingia", "shl", "The best sales deck is a customer explaining your product to another customer."],
    ["Lenny Rachitsky", "lennysan", "Activation isn't a moment. It's the earliest action that predicts someone sticks around."],
    ["April Dunford", "aprildunford", "If you can't say who you're better than and why, you don't have positioning. You have a tagline."],
    ["Dave Gerhardt", "davegerhardt", "Write the post you'd send to one customer. Then post it."],
    ["Amanda Natividad", "amandanat", "Zero-click content: give the whole answer in the post. The click is a bonus, not the point."],
    ["Justin Welsh", "thejustinwelsh", "A hook is a promise. The rest of the post is keeping it."],
    ["Kyle Poyar", "poyark", "Usage-based pricing works when value grows with usage. Contracts are a good fit."],
    ["Emily Kramer", "emilykramer", "B2B marketing for small teams: pick one channel, do it every week for a quarter."],
    ["Jason Lemkin", "jasonlk", "Your first 10 customers should be able to call your cell phone."],
    ["Chris Walker", "chriswalker171", "Demand creation is teaching people a problem they didn't know they had."],
    ["Katelyn Bourgoin", "triggerstrategy", "Buyers don't search for your category. They search for the moment that hurt."],
    ["Peep Laja", "peeplaja", "Most pricing pages fail one test: can I tell which plan is for me in five seconds?"],
  ];
  const day = 86_400_000; const now = Date.now();
  return raw.map(([author, handle, text], n) => ({ id: String(18_000_000_000_000_000 + n * 7919), text, url: `https://x.com/${handle}/status/${18_000_000_000_000_000 + n * 7919}`, author, handle, at: new Date(now - (n * 3 + 1) * day).toISOString() }));
}
