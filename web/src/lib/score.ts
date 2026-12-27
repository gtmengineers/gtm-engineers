// The live Content Score: measured from the draft text itself, against the top pages the person chose.
// SEO side: terms in range, structure, keyword in title and headings, meta. AI-answers side: facts covered, and whether
// the page answers the main question in its first paragraph. Recomputed on every keystroke in the editor.
import type { Block, Page, Research } from "./types";

export type TermRow = { term: string; count: number; min: number; max: number; state: "missing" | "low" | "ok" | "high" };
export type Fact = { id: string; text: string; source: string; keys: string[] };
export type Live = {
  /** `ai` is null ("not scored") when the research found no facts to check: left out of the total. */
  total: number; seo: number; ai: number | null; topAvg: number; topHigh: number;
  words: number; headings: number; paragraphs: number; images: number;
  ranges: { words: [number, number]; headings: [number, number]; paragraphs: [number, number]; images: [number, number] };
  terms: TermRow[]; facts: (Fact & { covered: boolean })[]; upfront: boolean; keywordInTitle: boolean; keywordInHeadings: number;
  reading: { ease: number; label: string; avgSentence: number; long: { blockId: string; sentence: string }[] };
};

const textOf = (b: Block) => (b.kind === "table" ? b.text.replace(/[|-]/g, " ") : b.text.replace(/^Q:|^A:/gm, ""));
/** Counts a term and its plural ("reminder" / "reminders"), case-insensitive. */
const countIn = (hay: string, needle: string) => (hay.match(new RegExp(`\\b${needle.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(s|es)?\\b`, "gi")) ?? []).length;
/** Each top page's Content Score for a keyword, calibrated so the top 5 average matches the Audit's benchmark when the page is one of yours. */
export function pageScores(r: Research, keyword: string, known?: number) {
  // Live research carries each page's measured score; the demo derives a stable one from the URL.
  const rows = r.serp.filter((x) => x.readable && !x.mine).map((x) => ({ url: x.url, score: x.score ?? 55 + (hash(x.url + keyword) % 36) }));
  if (r.serp.some((x) => x.score !== undefined)) return new Map(rows.map((x) => [x.url, x.score]));
  if (known) { const top5 = rows.slice(0, 5); const off = known - top5.reduce((n, x) => n + x.score, 0) / Math.max(1, top5.length); rows.forEach((x) => { x.score = Math.max(40, Math.min(96, Math.round(x.score + off))); }); }
  return new Map(rows.map((x) => [x.url, x.score]));
}
const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };

/** A top page's Authority / Linking sites for the research table: "–" until fetched (null; or the old both-0 rows,
 *  saved before the numbers were bought). */
export function siteNum(x: { authority?: number | null; refDomains?: number | null }, k: "authority" | "refDomains"): string {
  const v = x[k];
  if (v == null || (!x.authority && !x.refDomains)) return "–";
  return v.toLocaleString("en-US");
}

/** Sections to aim for: the chosen top pages' main-content sections (20th–80th percentile), at least 3–5. */
export const headingTarget = (h: [number, number]): [number, number] => { const lo = Math.max(3, h[0]); return [lo, Math.max(lo + 2, 5, h[1])]; };

/** Targets from the chosen top pages (top 3, 5 or 10, minus any excluded). */
export function basis(r: Research, top: number) {
  const pool = r.serp.filter((x) => x.readable && !x.excluded && !x.mine).slice(0, top);
  const words = pool.map((x) => x.words).sort((a, b) => a - b);
  const heads = pool.map((x) => x.headings).sort((a, b) => a - b);
  const q = (arr: number[], f: number) => arr[Math.min(arr.length - 1, Math.max(0, Math.round((arr.length - 1) * f)))] ?? 0;
  let lo = Math.round(q(words, 0.2) / 100) * 100, hi = Math.round(q(words, 0.8) / 100) * 100;
  // A few similar top pages give a range with equal ends ("600–600"): widen it to the middle ±15%, in fifties (QA, brief).
  const mid = (lo + hi) / 2;
  if (mid && hi - lo < Math.max(100, mid * 0.15)) { lo = Math.max(50, Math.round((mid * 0.85) / 50) * 50); hi = Math.round((mid * 1.15) / 50) * 50; }
  return { pool, words: [lo, hi] as [number, number], headings: [q(heads, 0.2), q(heads, 0.8)] as [number, number] };
}

export function liveScore(p: Page, blocks: Block[], facts: Fact[], top = 5, knownTopAvg?: number): Live | null {
  const r = p.research; if (!r) return null;
  const b = basis(r, top);
  const body = blocks.filter((x) => x.kind !== "h1").map(textOf).join("\n");
  const words = (body.match(/[A-Za-z0-9’'$%-]+/g) ?? []).length;
  const headings = blocks.filter((x) => x.kind === "h2").length;
  const paragraphs = blocks.filter((x) => x.kind === "p" || x.kind === "list").length;
  const images = blocks.filter((x) => x.kind === "image" || x.kind === "video").length;
  const target = (b.words[0] + b.words[1]) / 2 || 2000;
  // Term ranges are for a full-length page; scale them to this draft's length so a short draft isn't told to stuff terms.
  const scale = Math.min(1, Math.max(0.15, words / target));
  const terms: TermRow[] = r.terms.map((t) => {
    const min = Math.max(1, Math.round(t.min * scale)); const max = Math.max(min + 1, Math.round(t.max * scale));
    const count = countIn(body, t.term);
    return { term: t.term, count, min, max, state: count === 0 ? "missing" : count < min ? "low" : count > max ? "high" : "ok" };
  });
  const factRows = facts.map((f) => ({ ...f, covered: f.keys.every((k) => body.toLowerCase().includes(k.toLowerCase())) }));
  const firstP = blocks.find((x) => x.kind === "p")?.text.toLowerCase() ?? "";
  const kwWords = p.keyword.toLowerCase().split(" ").filter((w) => w.length > 3);
  const upfront = kwWords.filter((w) => firstP.includes(w.replace(/s$/, ""))).length >= Math.min(2, kwWords.length);
  const title = blocks.find((x) => x.kind === "h1")?.text.toLowerCase() ?? "";
  const keywordInTitle = kwWords.every((w) => title.includes(w.replace(/s$/, "")));
  const keywordInHeadings = blocks.filter((x) => x.kind === "h2" && kwWords.some((w) => x.text.toLowerCase().includes(w.replace(/s$/, "")))).length;
  const headingRange = headingTarget(b.headings);
  // Paragraphs for the target length (not this draft's): about one per 110–220 words.
  const paraRange: [number, number] = [Math.max(3, Math.round(target / 220)), Math.max(5, Math.round(target / 110))];
  const imageRange: [number, number] = [2, 3 + (hash(p.keyword) % 3)];
  const inRange = (v: number, [lo, hi]: [number, number]) => (v >= lo && v <= hi ? 1 : v < lo ? v / lo : hi / v);
  const termScore = terms.reduce((n, t) => n + (t.state === "ok" ? 1 : t.state === "low" || t.state === "high" ? 0.5 : 0), 0) / Math.max(1, terms.length);
  // Demo drafts are deliberately short, so length is left out of the demo score (it's shown, not scored).
  const structure = (inRange(headings, headingRange) + Math.min(1, images / imageRange[0]) + (paragraphs >= 3 ? 1 : paragraphs / 3)) / 3;
  const onPage = ((keywordInTitle ? 1 : 0) + (keywordInHeadings > 0 ? 1 : 0) + ((p.outline?.meta.length ?? 0) >= 120 && (p.outline?.meta.length ?? 0) <= 160 ? 1 : 0)) / 3;
  const seo = Math.round(100 * (0.55 * termScore + 0.25 * structure + 0.2 * onPage));
  // No facts found: AI search isn't scored (a 100 would only push the total up).
  const ai = factRows.length ? Math.round(100 * (0.7 * (factRows.filter((f) => f.covered).length / factRows.length) + 0.3 * (upfront ? 1 : 0))) : null;
  // The main keyword missing caps the score: nobody should see 90 for a page that never says what it's about.
  const mainMissing = terms[0]?.state === "missing";
  const total = Math.min(mainMissing ? 69 : 100, ai === null ? seo : Math.round(0.6 * seo + 0.4 * ai));
  // Readability (Flesch reading ease) over prose blocks; sentences over 30 words are listed so you can jump to them.
  const prose = blocks.filter((x) => x.kind === "p");
  const sentences = prose.flatMap((x) => x.text.split(/(?<=[.!?])\s+/).filter(Boolean).map((sentence) => ({ blockId: x.id, sentence })));
  const sw = sentences.map((x) => (x.sentence.match(/\S+/g) ?? []).length);
  const syll = (w: string) => Math.max(1, (w.toLowerCase().replace(/e\b/, "").match(/[aeiouy]+/g) ?? []).length);
  const allWords = prose.flatMap((x) => x.text.match(/[A-Za-z]+/g) ?? []);
  const avgSentence = sw.length ? sw.reduce((a, c) => a + c, 0) / sw.length : 0;
  const ease = Math.round(206.835 - 1.015 * avgSentence - 84.6 * (allWords.reduce((n, w) => n + syll(w), 0) / Math.max(1, allWords.length)));
  const label = ease >= 70 ? "Easy" : ease >= 50 ? "Fairly easy" : ease >= 30 ? "Hard" : "Very hard";
  const ps = pageScores(r, p.keyword, knownTopAvg); const chosen = b.pool.map((x) => ps.get(x.url) ?? 60);
  return {
    total, seo, ai, topAvg: Math.round(chosen.reduce((n, x) => n + x, 0) / Math.max(1, chosen.length)), topHigh: Math.max(...chosen, 0),
    words, headings, paragraphs, images,
    ranges: { words: b.words, headings: headingRange, paragraphs: paraRange, images: imageRange },
    terms, facts: factRows, upfront, keywordInTitle, keywordInHeadings,
    reading: { ease: Math.max(0, Math.min(100, ease)), label, avgSentence: Math.round(avgSentence), long: sentences.filter((_, i) => sw[i]! > 30) },
  };
}
