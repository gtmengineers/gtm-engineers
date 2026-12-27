// Which searches share one page: the free rules (no AI call). Used by the keyword plan on the server
// (pipeline/search/keywords.ts, then Jev for the pairs the rules can't decide) and in the browser to regroup plans saved
// before a rule existed.
import { undot } from "@/lib/search-stage";

export const STOP = new Set(["a", "an", "the", "for", "of", "to", "in", "on", "and", "or", "with", "my", "your", "is", "are", "what", "how", "do", "does", "i", "can", "best", "top"]);
export const stem = (w: string) => w.replace(/(ies)$/, "y").replace(/([^s])s$/, "$1").replace(/^(.{4,})ing$/, "$1").replace(/^ops?$/, "operation").replace(/^centre$/, "center");
export const tokens = (k: string) => undot(k).split(/[^a-z0-9]+/).filter((w) => w && !STOP.has(w)).map(stem);
export const jaccard = (a: string[], b: string[]) => { const A = new Set(a), B = new Set(b); let i = 0; for (const x of A) if (B.has(x)) i++; return A.size + B.size ? i / (A.size + B.size - i) : 0; };
/** What the rules need from a search: its words, volume, and (optional) who ranks with which URL. */
export type Kwish = { keyword: string; volume?: number; ranks?: Record<string, number | null | undefined>; urls?: Record<string, string>;
  /** Google's top 10 for the search: pages that rank for both say one page can serve both. */
  serp?: string[] };

// ---- shared Google results (after claude-seo's serp_overlap) -------------------------------------------
// Google is the judge of "one page or two": when the same pages rank for both searches, one page serves both. Counted on
// the top 10, URLs compared without scheme, www, query or trailing slash.
/** 4+ of the top 10 shared: one page. */
export const SERP_SAME = 4;
/** 0–2 shared (both with a full top 10): two pages, whatever the words say. 3 is shaky: the word rules and Jev decide. */
export const SERP_APART = 2;
export const normUrl = (u: string) => u.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/[?#].*$/, "").replace(/\/+$/, "");
export function serpShared(a?: string[], b?: string[]): number | null {
  if (!a?.length || !b?.length || a.length < 5 || b.length < 5) return null;
  const A = new Set(a.slice(0, 10).map(normUrl)); let n = 0;
  for (const u of new Set(b.slice(0, 10).map(normUrl))) if (A.has(u)) n++;
  return n;
}

/** Acronyms the keywords spell out themselves: "network operations center" and a separate "noc" → noc = those words. */
export function acronymsOf(list: { keyword: string }[]): Map<string, string[]> {
  const words = new Set(list.flatMap((k) => tokens(k.keyword)));
  const out = new Map<string, string[]>();
  for (const k of list) {
    const t = undot(k.keyword).split(/[^a-z0-9]+/).filter((w) => w && !STOP.has(w));
    for (let n = 3; n <= 4; n++) for (let i = 0; i + n <= t.length; i++) {
      const phrase = t.slice(i, i + n); const ac = phrase.map((w) => w[0]).join("");
      if (words.has(ac) && !out.has(ac)) out.set(ac, phrase.map(stem));
    }
  }
  return out;
}
// What a search is looking for, beyond its subject.
// Two searches share a page only when they want the same kind of page about the same subject. First match wins.
const FACETS: [string, RegExp][] = [
  ["jobs", /\b(jobs?|careers?|salary|salaries|hiring|interview|resume|analyst|engineer|technician|intern(ship)?)\b/],
  ["login", /\b(log ?in|sign ?in|portal|support number|phone number|customer support)\b/],
  ["course", /\b(courses?|certifications?|certified|training|tryhackme|walkthrough|exam|syllabus|pdf)\b/],
  ["free", /\b(free|open ?-?source)\b/],
  ["price", /\b(pricing|prices?|costs?|quotes?)\b/],
  ["vs", /\b(vs|versus|alternatives?|compare|comparison)\b/],
  ["tools", /\b(tools?|platforms?|software|apps?|scanners?|products?)\b/],
  ["provider", /\b(services?|providers?|compan(y|ies)|firms?|vendors?|agenc(y|ies)|partners?|solutions?|managed|as (a )?service|white ?label|24\/7)\b/],
];
/** Words that don't change the page: where, list words, "in cyber security" context. */
const FILLER = /\b(in |for )?(india|usa|us|united states|uk|united kingdom|canada|australia|singapore|uae|dubai|europe|hyderabad|bangalore|bengaluru|mumbai|delhi|pune|chennai|west of india|near me)\b|\b(list of|top \d+|top|best|leading)\b|\bin (cyber ?security|it|networking|computers?|technology|tech)\b/g;
/** A definition ("what is", "meaning") never shares a page with the subject itself. */
const DEF = /^(what|who) (is|are)\b|\bwhat (is|are)\b|\bmeaning\b|\bmeans\b|\bdefin\w*|\bstands? for\b|\bfull form\b|\bexplained\b/;
const SAME = (w: string) => w.replace(/^website$/, "site").replace(/^creat(e|ion|ing)?$/, "creat").replace(/^outsourc\w*$/, "outsourc").replace(/^consult\w*$/, "consult").replace(/^financ\w*$/, "financ").replace(/^scan\w*$/, "scan").replace(/^cybersecurity$/, "security");
/** Words that can drop off a long name without changing it ("network operations" = "network operations center"). */
const GENERIC = new Set(["center", "system", "process", "program", "team", "unit"]);
type Shape = { facet: string; def: boolean; tok: string[] };
export function shapeOf(keyword: string, ac: Map<string, string[]> = new Map()): Shape {
  const k = undot(keyword.toLowerCase()).replace(/\bmsps?\b/g, "managed it service provider").replace(/\binformation technology\b/g, "it").replace(/\bcyber security\b/g, "cybersecurity");
  const facet = FACETS.find(([, re]) => re.test(k))?.[0] ?? "topic";
  let rest = k.replace(FILLER, " ").replace(new RegExp(DEF.source, "g"), " ");
  for (const [, re] of FACETS) rest = rest.replace(new RegExp(re.source, "g"), " ");
  const tok = [...new Set(tokens(rest).flatMap((w) => ac.get(w) ?? [w]).map(SAME))].filter((w) => !FACETS.some(([, re]) => re.test(w)));
  return { facet, def: DEF.test(k), tok };
}
/** One page per cluster: same kind of page (provider, tools, pricing, jobs, a definition…) about the same subject: the
 *  same words in any order or form (acronyms spelled out, "eternal blue" = "eternalblue"), most words shared, a generic
 *  word dropped, or the same URL ranking top 10 for both. */
export function clusterKeywords<K extends Kwish>(list: K[], maxRelated = 10): { main: K; related: K[] }[] {
  const ac = acronymsOf(list);
  const sorted = [...list].sort((a, b) => (b.volume ?? 0) - (a.volume ?? 0) || a.keyword.length - b.keyword.length || a.keyword.localeCompare(b.keyword));
  const clusters: ({ main: K; related: K[] } & Shape & { sig: string; joined: string })[] = [];
  for (const k of sorted) {
    const sh = shapeOf(k.keyword, ac);
    const sig = [...sh.tok].sort().join(" "), joined = sh.tok.join("");
    const home = clusters.find((c) => {
      if (!sig) return !c.sig && c.main.keyword === k.keyword;
      if (sig === c.sig || joined === c.joined) return c.facet === sh.facet && c.def === sh.def;
      // Google's own answer first, when both searches have their top 10.
      const shared = serpShared(c.main.serp, k.serp);
      if (shared !== null && shared >= SERP_SAME) return true;
      if (shared !== null && shared <= SERP_APART) return false;
      if (c.facet !== sh.facet || c.def !== sh.def) return false;
      const j = jaccard(sh.tok, c.tok);
      if (j >= 0.8 && sh.tok.length >= 3) return true;
      const [small, big] = sh.tok.length <= c.tok.length ? [sh.tok, c.tok] : [c.tok, sh.tok];
      if (small.length >= 2 && big.length - small.length === 1 && small.every((w) => big.includes(w)) && GENERIC.has(big.find((w) => !small.includes(w))!)) return true;
      const sharedUrl = Object.entries(c.main.urls ?? {}).some(([d, u]) => k.urls?.[d] === u && (c.main.ranks?.[d] ?? 99) <= 10 && (k.ranks?.[d] ?? 99) <= 10);
      return sharedUrl && j >= 0.5;
    });
    if (home && home.related.length < maxRelated) home.related.push(k);
    else if (!home) clusters.push({ main: k, related: [], ...sh, sig, joined });
  }
  return clusters.map(({ main, related }) => ({ main, related }));
}

/** Saved plan ideas regrouped with today's rules: one row per page, the rest of the group as its related searches. The
 *  row kept is the first of the group in `list` order (put the ones to keep first); its searches add up. `ids` are every
 *  idea in the group, so Plan or Hide takes all of them. */
export function groupIdeas<T extends { id: string; keyword: string; tp: number; volume: number; related: string[] }>(list: T[]): (T & { ids: string[] })[] {
  const order = new Map(list.map((x, i) => [x.id, i]));
  return clusterKeywords(list, Infinity).map(({ main, related }) => {
    const all = [main, ...related].sort((a, b) => order.get(a.id)! - order.get(b.id)!); const keep = all[0]!; const rest = all.slice(1);
    if (!rest.length) return { ...keep, ids: [keep.id] };
    const words = [...new Set([...keep.related, ...rest.flatMap((r) => [r.keyword, ...r.related])])].filter((k) => k !== keep.keyword);
    return { ...keep, related: words, tp: keep.tp + rest.reduce((n, r) => n + r.tp, 0), ids: all.map((r) => r.id) };
  }).sort((a, b) => order.get(a.id)! - order.get(b.id)!);
}

type IdeaLike = { id: string; keyword: string; tp: number; volume: number; related: string[]; section: string; notForReason?: string };
/** The content ideas to show (Recommendations, its badge, Search home, the Board): saved ideas regrouped with today's
 *  rules, the one kept being one you already rank for, then the most searched. A group is gone once any of its searches
 *  is in the plan or was marked not relevant (`hiddenReason`). Most traffic first. */
export function contentIdeas<C extends IdeaLike>(cands: C[], planned: (keyword: string) => boolean, hiddenReason: string): (C & { ids: string[] })[] {
  const keepFirst = (c: C) => (c.notForReason ? 2 : c.section === "quick" || c.section === "strong" ? 0 : 1);
  const byId = new Map(cands.map((c) => [c.id, c]));
  return groupIdeas(cands.filter((c) => c.section !== "notfor" || c.notForReason === hiddenReason).sort((a, b) => keepFirst(a) - keepFirst(b) || b.tp - a.tp))
    .filter((gr) => (gr.section === "quick" || gr.section === "new") && !gr.ids.some((id) => { const c = byId.get(id)!; return planned(c.keyword) || c.notForReason === hiddenReason; }))
    .sort((a, b) => b.tp - a.tp);
}
