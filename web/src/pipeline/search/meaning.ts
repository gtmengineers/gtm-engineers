// A keyword that can mean two things: "how gtm works" is about Google Tag Manager in Google's top 10, but
// for a go-to-market company it means go-to-market. Free and on our side: the short forms in the keyword, how the top
// results spell them out, and how the company's own words do. When the results mostly mean one thing the company never
// says, and the company's words spell it another way, the brief asks "Which GTM do you mean?" before anything is written.
import type { Research } from "@/lib/types";

type Hit = { title: string; snippet?: string };
export type Meaning = NonNullable<Research["meaning"]>;

const STOP = new Set(["a", "an", "the", "and", "or", "for", "to", "of", "in", "on", "at", "by", "vs", "how", "what", "why", "who", "is", "are", "do",
  "does", "can", "best", "top", "free", "new", "use", "with", "my", "your", "our", "it", "its", "be", "get", "make", "work", "works", "tool", "tools", "guide",
  "list", "ideas", "tips", "near", "me", "you", "we", "app", "apps"]);
const SMALL = new Set(["to", "of", "and", "for", "&", "the", "a", "in", "on"]);

/** Tokens in the keyword that could be a short form: 2–5 letters, not an everyday word. */
export function shortForms(keyword: string): string[] {
  return [...new Set(keyword.toLowerCase().split(/[^a-z0-9]+/).filter((t) => /^[a-z][a-z0-9]{1,4}$/.test(t) && !STOP.has(t)))];
}

type Found = { key: string; label: string };
const keyOf = (words: string[]) => words.join(" ").toLowerCase();

/** Spelled-out forms of `term` in a text: runs of words whose first letters spell it ("go-to-market", "Google Tag
 *  Manager"). Counted only when written as a name (Title Case), joined by hyphens, or next to the short form itself, so
 *  ordinary prose ("good time management") doesn't count. */
export function expansions(term: string, text: string): Found[] {
  const letters = term.toLowerCase().replace(/[^a-z]/g, "").split("");
  const n = letters.length; if (n < 2) return [];
  const out: Found[] = []; const seen = new Set<string>();
  const near = new RegExp(`\\b${term}\\b`, "i");
  // Words with what joins each to the next (a hyphen or a space), so hyphenated runs are kept whole.
  const re = /[A-Za-z][A-Za-z']*|[-–]|[^A-Za-z\-–]+/g;
  const parts = text.match(re) ?? [];
  const words: { w: string; at: number; hyphenNext: boolean }[] = []; let pos = 0;
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i]!;
    if (/^[A-Za-z]/.test(p)) words.push({ w: p, at: pos, hyphenNext: parts[i + 1] === "-" || parts[i + 1] === "–" });
    else if (!/^[-–]$/.test(p) && !/^\s+$/.test(p) && words.length) words.push({ w: "", at: pos, hyphenNext: false });   // punctuation breaks a run
    pos += p.length;
  }
  for (let i = 0; i + n <= words.length; i++) {
    const run = words.slice(i, i + n);
    if (run.some((x) => !x.w)) continue;
    if (!run.every((x, k) => x.w[0]!.toLowerCase() === letters[k])) continue;
    if (SMALL.has(run[0]!.w.toLowerCase()) || SMALL.has(run[n - 1]!.w.toLowerCase())) continue;
    if (run.every((x) => x.w.toLowerCase() === term.toLowerCase())) continue;
    const hyphened = run.slice(0, -1).every((x) => x.hyphenNext);
    const named = run.every((x) => SMALL.has(x.w.toLowerCase()) || /^[A-Z]/.test(x.w));
    const around = text.slice(Math.max(0, run[0]!.at - 40), run[n - 1]!.at + run[n - 1]!.w.length + 40);
    if (!hyphened && !named && !near.test(around)) continue;
    const label = hyphened ? run.map((x) => x.w.toLowerCase()).join("-") : run.map((x) => x.w).join(" ");
    const key = keyOf(run.map((x) => x.w));
    if (!seen.has(key)) { seen.add(key); out.push({ key, label }); }
  }
  return out;
}

/** The question to ask, or null when the keyword means what the company means (or nothing is clear enough to ask). */
export function detectMeaning(keyword: string, hits: Hit[], about: string): Meaning | null {
  if (!about.trim() || hits.length < 3) return null;
  const aboutKeys = (t: string) => new Set(expansions(t, about).map((x) => x.key));
  const all = `${hits.map((h) => `${h.title} ${h.snippet ?? ""}`).join(" ")} ${about}`;
  for (const term of shortForms(keyword)) {
    // Only a real short form: written in capitals somewhere ("GTM"), not an everyday word.
    if (!new RegExp(`\\b${term.toUpperCase()}\\b`).test(all)) continue;
    // How the top results spell it out, by how many results use each.
    const count = new Map<string, { label: string; n: number }>();
    for (const h of hits.slice(0, 10)) {
      for (const f of expansions(term, `${h.title}. ${h.snippet ?? ""}`)) {
        const c = count.get(f.key) ?? { label: f.label, n: 0 }; c.n++; count.set(f.key, c);
      }
    }
    const ranked = [...count.entries()].sort((a, b) => b[1].n - a[1].n);
    const top = ranked[0]; if (!top) continue;
    const share = top[1].n / Math.min(10, hits.length);
    if (top[1].n < 3 && share < 0.3) continue;   // the results don't clearly mean one thing
    const ours = aboutKeys(term);
    if (ours.has(top[0])) continue;              // they mean what the company means
    const fit = expansions(term, about).filter((f) => f.key !== top[0]);
    if (!fit.length) continue;                   // the company never spells it out: nothing to compare with
    const options = [...fit.slice(0, 2).map((f) => ({ label: f.label, fits: true, results: count.get(f.key)?.n ?? 0 })), { label: top[1].label, fits: false, results: top[1].n }];
    return { term: term.toUpperCase(), top: top[1].label, options };
  }
  return null;
}

/** The company's own words, for the comparison: name, what they do and sell, facts, buyers. */
export function aboutText(c: { company?: string; pitch?: string; offerings?: unknown[]; productFacts?: unknown[]; buyers?: string } | null | undefined): string {
  if (!c) return "";
  const list = (x: unknown[] | undefined) => (x ?? []).map((o) => (typeof o === "string" ? o : (o as { name?: string })?.name ?? "")).filter(Boolean);
  return [c.company, c.pitch, ...list(c.offerings), ...list(c.productFacts), c.buyers].filter(Boolean).join(". ").slice(0, 4000);
}
