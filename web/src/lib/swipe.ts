"use client";
import { adaptivePoll } from "@/lib/poll";
// Swipe files: workspace-level folders of things saved from anywhere (posts, ads, pages, images, emails, threads,
// videos), each a starting point for an agent.
// Browser-side like the other demo stores; the Chrome extension hands off through /swipe/save
// (see extension/README.md).
import { useEffect, useSyncExternalStore } from "react";
import { isLive } from "./mode";
import { savingStopped, serverReady, syncWithServer } from "./state-sync";
import { cleanInput, guessType, LIMITS, type Analysis, type Folder, type Imports, type SwipeGroup, type SwipeItem, type SwipeType } from "./swipe-core";
export * from "./swipe-core";

type State = { folders: Folder[]; items: SwipeItem[]; trash?: { folder: Folder; items: SwipeItem[] }; imports?: Imports; analyses?: { day: string; used: number; last: Record<string, Analysis> } };

const KEY = isLive() ? "gtm-swipe-live-v1" : "gtm-swipe-v1";
const DAY = 86_400_000;
const uid = () => Math.random().toString(36).slice(2, 10);
const now = () => Date.now();

function demo(): State {
  const t = now();
  const folders: Folder[] = [
    { id: "f-hooks", name: "Post hooks", at: t - 30 * DAY },
    { id: "f-ads", name: "Ads we like", at: t - 28 * DAY },
    { id: "f-pages", name: "Landing pages", at: t - 21 * DAY },
    { id: "f-emails", name: "Emails and newsletters", at: t - 14 * DAY },
    { id: "f-cold", name: "Cold emails", at: t - 9 * DAY, group: "outbound" },
  ];
  const it = (folder: string, type: SwipeType, title: string, url: string, days: number, extra: Partial<SwipeItem> = {}): SwipeItem =>
    ({ id: uid(), folder, type, title, url, tags: [], auto: true, by: "Ana Ruiz", at: t - days * DAY - 3_600_000 * (days % 7), source: days % 3 ? "extension" : "app", ...extra });
  const items: SwipeItem[] = [
    it("f-hooks", "post", "We found 212 contracts that auto-renewed last year", "https://www.linkedin.com/posts/maya-lindqvist_contracts-renewals", 2, { text: "We found 212 contracts that auto-renewed last year.\n\nNobody decided to renew them. Nobody decided not to.", note: "Number-first hook. Use for renewals.", tags: ["LinkedIn", "Number hook", "Before / after"] }),
    it("f-hooks", "post", "Our ops 'stack' before: 14 spreadsheets", "https://www.linkedin.com/posts/daniel-okafor_ops-stack", 4, { text: "Our ops 'stack' before: 14 spreadsheets.\nAfter: 3 tools and a rule.", note: "Before/after in two lines", tags: ["LinkedIn", "Before / after", "Number hook"] }),
    it("f-hooks", "thread", "Unpopular opinion: most small companies don't need a lawyer for most contracts", "https://x.com/tombecker/status/18492", 6, { text: "Unpopular opinion: most small companies don't need a lawyer for most contracts.", tags: ["X", "Contrarian"] }),
    it("f-hooks", "post", "7 clauses I check before signing any vendor contract", "https://www.linkedin.com/posts/priya-raman_7-clauses", 9, { text: "7 clauses I check before signing any vendor contract (save this):", note: "Carousel format; list post", tags: ["LinkedIn", "List", "Number hook"] }),
    it("f-hooks", "video", "60-second contract teardown", "https://www.youtube.com/watch?v=contract-teardown", 12, { note: "Talking head, captions burned in", tags: ["YouTube", "How-to"] }),
    it("f-ads", "ad", "Ironclad: Close contracts 3x faster", "https://www.facebook.com/ads/library/?id=ironclad-3x", 1, { text: "Draft, negotiate and sign in one workspace. Trusted by 2,000+ teams.", note: "Clean proof line, plain CTA", tags: ["Meta", "Social proof", "Number hook"] }),
    it("f-ads", "ad", "PandaDoc: Stop chasing signatures", "https://adstransparency.google.com/advertiser/pandadoc", 3, { text: "Send, track and e-sign documents. Free trial, no card.", tags: ["Google", "Offer"] }),
    it("f-ads", "ad", "Juro: The contract platform legal loves", "https://www.linkedin.com/ad-library/detail/juro", 8, { text: "Contracts your whole company can self-serve. Book a demo.", note: "LinkedIn document ad; 4 slides", tags: ["LinkedIn", "Offer"] }),
    it("f-ads", "image", "Calendar visual with one date circled", "https://dribbble.com/shots/renewal-calendar", 15, { note: "Good for the renewals set", tags: ["Product demo"] }),
    it("f-pages", "page", "Linear: pricing page", "https://linear.app/pricing", 5, { note: "Plan table with one recommended plan", tags: ["Pricing"] }),
    it("f-pages", "page", "Notion: templates gallery", "https://www.notion.so/templates", 10, { note: "Template gallery as a lead magnet; like our clause library", tags: ["Free resource"] }),
    it("f-pages", "page", "Ramp: customer story with a number in the title", "https://ramp.com/customers", 13, { tags: ["Customer story", "Number hook"] }),
    it("f-pages", "page", "SpotDraft: CLM for small teams", "https://www.spotdraft.com/clm", 20, { note: "Competitor page targeting our keyword", tags: ["Comparison"] }),
    it("f-emails", "email", "Lenny's Newsletter: one idea, three examples", "https://www.lennysnewsletter.com/p/how-to-determine-your-activation", 7, { note: "Structure for our issue lead", tags: ["Email", "How-to"] }),
    it("f-emails", "email", "Morning Brew: subject line with a number", "https://www.morningbrew.com/daily", 11, { text: "Subject: 3 things that happened while you slept", tags: ["Email", "Number hook"] }),
    it("f-emails", "email", "Superhuman: welcome email", "https://superhuman.com/blog", 18, { note: "Short, one action", tags: ["Email"] }),
    it("f-cold", "email", "Cold email: one line about their open role", "https://www.lavender.ai/blog/cold-email-examples", 3, { text: "Saw you're hiring a Head of Ops. Most teams that hire for ops are still tracking renewals in a spreadsheet. Worth a look?", note: "Signal in line one, question at the end", tags: ["Email", "Question"] }),
    it("f-cold", "email", "Three-line follow-up that got a reply", "https://www.saleshandy.com/blog/follow-up-email", 6, { text: "Bumping this once. If renewals aren't a headache, I'll close the loop here.", tags: ["Email"] }),
  ];
  return { folders, items };
}

let state: State = { folders: [], items: [] };
const serverSnap: State = { folders: [], items: [] };
let loaded = false;
const listeners = new Set<() => void>();
const emit = () => { listeners.forEach((l) => l()); if (loaded && !savingStopped("swipe")) try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* private window */ } };
const subscribe = (l: () => void) => { listeners.add(l); return () => { listeners.delete(l); }; };
const set = (fn: (s: State) => void) => { const n = structuredClone(state); fn(n); state = n; emit(); };

function load() {
  if (loaded) return;
  loaded = true;
  // Live: an empty library, never the demo items; the company's shared copy then loads from the server.
  const empty = (): State => ({ folders: [], items: [] });
  try { const raw = localStorage.getItem(KEY); state = raw ? JSON.parse(raw) : isLive() ? empty() : demo(); } catch { state = isLive() ? empty() : demo(); }
  emit();
  syncWithServer({ key: "swipe", get: () => state, replace: (doc: State) => { state = doc; emit(); }, subscribe });
  // Saves from the extension wait on the server; pull them in now, when the tab comes back, and on a timer.
  void pull();
  window.addEventListener("focus", () => void pull());
  adaptivePoll(() => pull(), { fast: 8000 });   // a click, a new save or the tab coming back speeds it up
}

let pulling = false;
/** Takes waiting saves (extension, pasted pictures) into the swipe file, then clears them on the server. */
async function pull(): Promise<number> {
  if (pulling || !serverReady("swipe")) return 0;
  pulling = true;
  try {
    const r = await fetch("/api/swipe/inbox", { cache: "no-store" }); if (!r.ok) return 0;
    const items = ((await r.json()).items ?? []) as SwipeItem[]; if (!items.length) return 0;
    set((s) => {
      for (const raw of items) {
        const c = cleanInput({ url: raw.url, title: raw.title, text: raw.text, note: raw.note, folder: raw.folder || "-" });
        if (!c.ok || s.items.some((i) => i.id === raw.id)) continue;
        let folder = "";
        if (raw.folder) {
          let f = s.folders.find((x) => x.id === raw.folder || x.name.toLowerCase() === raw.folder.toLowerCase());
          if (!f) { f = { id: `f-${uid()}`, name: c.v.folder, at: now() }; s.folders.push(f); }
          folder = f.id;
        }
        // The other boards it was saved to, by name (made if new) → ids.
        const also = (raw.also ?? []).map((nm) => { const n = String(nm).slice(0, LIMITS.folder).trim(); if (!n) return ""; let f = s.folders.find((x) => x.id === n || x.name.toLowerCase() === n.toLowerCase()); if (!f) { f = { id: `f-${uid()}`, name: n, at: now() }; s.folders.push(f); } return f.id; }).filter((x) => x && x !== folder);
        const it: SwipeItem = { ...raw, also: also.length ? also : undefined, url: c.v.url, title: c.v.title, text: c.v.text, note: c.v.note, folder, tags: (raw.tags ?? []).map((t) => String(t).slice(0, LIMITS.tag)).slice(0, LIMITS.tags) };
        const same = s.items.findIndex((i) => i.url === it.url && i.folder === folder);
        if (same >= 0) s.items.splice(same, 1, { ...s.items[same]!, ...it, note: it.note ?? s.items[same]!.note }); else s.items.unshift(it);
      }
      s.items.sort((a, b) => b.at - a.at);
    });
    await fetch("/api/swipe/inbox", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ack: items.map((i) => i.id) }) });
    return items.length;
  } catch { return 0; } finally { pulling = false; }
}

export function useSwipe(): State & { loaded: boolean } {
  const s = useSyncExternalStore(subscribe, () => state, () => serverSnap);
  useEffect(() => { load(); }, []);
  return { ...s, loaded: loaded && s !== serverSnap };
}

export const swipe = {
  pull,
  addFolder(name: string, group?: SwipeGroup) { const id = `f-${uid()}`; set((s) => { s.folders.push({ id, name: name.trim(), at: now(), group }); }); return id; },
  renameFolder(id: string, name: string) { set((s) => { const f = s.folders.find((x) => x.id === id); if (f && name.trim()) f.name = name.trim(); }); },
  deleteFolder(id: string) { set((s) => { const f = s.folders.find((x) => x.id === id); if (!f) return; s.trash = { folder: f, items: s.items.filter((i) => i.folder === id) }; s.folders = s.folders.filter((x) => x.id !== id); s.items = s.items.filter((i) => i.folder !== id); }); },
  undoDelete() { set((s) => { if (!s.trash) return; s.folders.push(s.trash.folder); s.items.push(...s.trash.items); s.trash = undefined; }); },
  /** Saves into a folder by id or by name (the extension sends names; an unknown name makes the folder). */
  save(raw: Omit<SwipeItem, "id" | "at" | "folder" | "tags" | "by"> & { folder: string; tags?: string[]; by?: string }) {
    load();
    const c = cleanInput(raw as unknown as Record<string, unknown>);
    if (!c.ok) throw new Error(c.why);
    const it = { ...raw, ...c.v, type: c.v.type ?? raw.type ?? guessType(c.v.url, c.v.image, c.v.text) };
    const id = uid();
    let folder = state.folders.find((f) => f.id === it.folder || f.name.toLowerCase() === it.folder.trim().toLowerCase());
    if (!folder) folder = { id: `f-${uid()}`, name: it.folder.trim() || "Unsorted", at: now() };
    const f = folder;
    const same = state.items.find((i) => i.url === it.url && i.folder === f.id);  // saved twice (or the save tab reloaded): bring it to the top
    if (same) { set((s) => { const i = s.items.findIndex((x) => x.id === same.id); const [x] = s.items.splice(i, 1); s.items.unshift({ ...x!, at: now(), note: it.note ?? x!.note }); }); return { id: same.id, folder: f, item: { ...same, at: now() } }; }
    const item: SwipeItem = { ...it, id, folder: f.id, tags: it.tags ?? [], by: it.by ?? "You", at: now() };
    set((s) => { if (!s.folders.some((x) => x.id === f.id)) s.folders.push(f); s.items.unshift(item); });
    return { id, folder: f, item };
  },
  remove(id: string) { set((s) => { s.items = s.items.filter((i) => i.id !== id); }); },
  restore(item: SwipeItem) { set((s) => { if (!s.items.some((i) => i.id === item.id)) s.items.unshift(item); }); },
  move(id: string, folder: string) { set((s) => { const i = s.items.find((x) => x.id === id); if (i) { i.folder = folder; if (i.also) i.also = i.also.filter((x) => x !== folder); } }); },
  /** Put a saved item on another board too, or take it off one. */
  alsoIn(id: string, folder: string, on: boolean) { set((s) => { const i = s.items.find((x) => x.id === id); if (!i || !folder || folder === i.folder) return; const a = new Set(i.also ?? []); if (on) a.add(folder); else a.delete(folder); i.also = a.size ? [...a] : undefined; }); },
  edit(id: string, patch: Partial<Pick<SwipeItem, "note" | "tags" | "title">>) { set((s) => { const i = s.items.find((x) => x.id === id); if (i) Object.assign(i, patch); }); },
  isSaved(url: string) { return state.items.some((i) => i.url === url); },
  /** Adds imported things into a folder (made if missing), skipping anything already saved (same extId or URL).
   * Every field goes through the same input rules as a save. */
  importItems(folderName: string, group: SwipeGroup | undefined, rows: { extId: string; url: string; title: string; text?: string; type: SwipeType; by?: string; at?: number; source: "x" | "instagram" }[]) {
    load();
    let added = 0, skipped = 0;
    set((s) => {
      let f = s.folders.find((x) => x.name.toLowerCase() === folderName.toLowerCase());
      if (!f) { f = { id: `f-${uid()}`, name: folderName.slice(0, LIMITS.folder), at: now(), group }; s.folders.push(f); }
      const have = new Set(s.items.flatMap((i) => [i.extId, i.url].filter(Boolean) as string[]));
      for (const r of rows) {
        const c = cleanInput({ url: r.url, title: r.title.slice(0, LIMITS.title), text: r.text?.slice(0, LIMITS.text), type: r.type, folder: f.name });
        if (!c.ok || have.has(r.extId) || have.has(c.v.url)) { skipped++; continue; }
        have.add(r.extId); have.add(c.v.url);
        s.items.push({ id: uid(), folder: f.id, type: r.type, title: c.v.title, url: c.v.url, text: c.v.text, tags: [], by: r.by ?? "You", at: r.at && r.at <= now() ? r.at : now(), source: r.source, extId: r.extId });
        added++;
      }
      s.items.sort((a, b) => b.at - a.at);
    });
    return { added, skipped };
  },
  /** Runs one analysis of up to ANALYSE.maxItems items, within the daily cap. Returns null when the cap is used up. */
  analyse(scope: string, items: SwipeItem[]): Analysis | null {
    load();
    const day = new Date().toISOString().slice(0, 10);
    const used = state.analyses?.day === day ? state.analyses.used : 0;
    if (used >= ANALYSE.perDay) return null;
    const a = { scope, ...patterns(items.slice(0, ANALYSE.maxItems)), at: now() };
    set((s) => { const last = s.analyses?.day === day ? s.analyses.last : (s.analyses?.last ?? {}); s.analyses = { day, used: used + 1, last: { ...last, [scope]: a } }; });
    return a;
  },
  setImports(patch: Imports) { set((s) => { s.imports = { ...s.imports, ...patch, x: patch.x ? { ...s.imports?.x, ...patch.x } : s.imports?.x, instagram: patch.instagram ? { ...s.imports?.instagram, ...patch.instagram } : s.imports?.instagram }; }); },
};

export const savedAgo = (at: number) => { const d = Math.floor((now() - at) / DAY); return d <= 0 ? "today" : d === 1 ? "yesterday" : d < 30 ? `${d} days ago` : new Date(at).toLocaleDateString("en-US", { day: "numeric", month: "short" }); };

// ---- The one-line read and the folder analysis, within limits. Live: the customer's own Claude reads the items
// (their plan, no cost to us). Demo: plain rules over the saved text, so the shape is real.
export const ANALYSE = { maxItems: 50, perDay: 10 };
export function analysesLeft(s: { analyses?: { day: string; used: number } }) {
  const day = new Date().toISOString().slice(0, 10);
  return ANALYSE.perDay - (s.analyses?.day === day ? s.analyses.used : 0);
}
const firstLine = (i: SwipeItem) => (i.text ?? i.title).split("\n")[0]!.trim();
const traits = (i: SwipeItem) => {
  const t = `${i.title} ${i.text ?? ""}`; const f = firstLine(i);
  return {
    number: /\d/.test(f),
    question: /\?\s*$/.test((i.text ?? i.title).trim()) || /\?/.test(f),
    contrarian: /unpopular opinion|don't need|stop |nobody|myth|wrong/i.test(t),
    list: /^\s*\d+\s+(things|ways|clauses|steps|mistakes|reasons)/i.test(f) || /\n\s*(\d+[.)]|→|-)\s/.test(i.text ?? ""),
    proof: /trusted by|customers|teams|\d+%|\dx|\d+ (hours|days)/i.test(t),
    offer: /free trial|book a demo|no card|get started|try /i.test(t),
    story: /we found|last year|before:|after:|i (saw|used|spent)/i.test(t),
  };
};
/** One line on why a saved thing works. */
export function whyItWorks(i: SwipeItem): string {
  const x = traits(i); const bits: string[] = [];
  if (x.contrarian) bits.push("a contrarian hook");
  if (x.story) bits.push("a real before-and-after");
  if (x.number && !x.list) bits.push("a specific number up front");
  if (x.list) bits.push("a numbered list people save");
  if (x.proof) bits.push("proof in the first lines");
  if (x.offer) bits.push("one clear, low-risk ask");
  if (x.question) bits.push("ends on a question");
  if (!bits.length) bits.push(i.type === "page" ? "one clear promise in the headline" : "a plain, specific promise");
  const s = bits.slice(0, 2).join(" + ");
  return s[0]!.toUpperCase() + s.slice(1) + ".";
}
const pct = (k: number, n: number) => `${k} of ${n}`;
function patterns(items: SwipeItem[]): { n: number; line: string; points: string[] } {
  const n = items.length; const t = items.map(traits);
  const c = (k: keyof ReturnType<typeof traits>) => t.filter((x) => x[k]).length;
  const ranked = ([
    ["number", "lead with a number", "Lead with a specific number in the first line"],
    ["list", "are numbered lists", "Numbered lists: easy to save and share"],
    ["proof", "show proof early", "Put proof (customers, %, time saved) in the first two lines"],
    ["contrarian", "open with a contrarian take", "A contrarian opener earns the click"],
    ["story", "tell a before-and-after", "A real before-and-after beats a feature list"],
    ["offer", "end on one low-risk ask", "End on one low-risk ask (free trial, no card)"],
    ["question", "end with a question", "End with a question to pull replies"],
  ] as const).map(([k, short, point]) => ({ k, short, point, v: c(k) })).filter((x) => x.v > 0).sort((a, b) => b.v - a.v);
  if (!n) return { n, line: "Nothing to analyze yet.", points: [] };
  const top = ranked.slice(0, 2);
  const line = top.length ? `${pct(top[0]!.v, n)} ${top[0]!.short}${top[1] ? `; ${pct(top[1].v, n)} ${top[1].short}` : ""}.` : `${n} saved; no strong shared pattern yet.`;
  const avg = Math.round(items.reduce((a, i) => a + firstLine(i).split(/\s+/).length, 0) / n);
  const points = [...ranked.slice(0, 2).map((r) => r.point), `Opening lines average ${avg} words: keep yours under ${Math.max(8, avg + 2)}`];
  return { n, line, points: points.slice(0, 3) };
}
