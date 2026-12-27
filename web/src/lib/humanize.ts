// AI detector + Humanize: finds sentences that read machine-written (stock AI words and openers, "not just … but",
// padded hedges, very long sentences) and the plain rewrite Claude proposes for each.
// Our AI never writes: in the product the rewrite is your Claude's; here it's the demo's stand-in.
import type { Block } from "./types";

const WORDS: [RegExp, string][] = [
  [/\bIn today's (fast-paced )?(business )?(world|landscape)?,?\s*/i, ""], [/\bWhen it comes to\b/i, "For"], [/\bWhether you're\b/i, "If you're"],
  [/\bseamless(ly)?\b/gi, "smooth$1"], [/\bcrucial\b/gi, "important"], [/\bleverag(e|ing)\b/gi, "us$1"], [/\brobust\b/gi, "solid"],
  [/\bstreamlin(e|es|ing)\b/gi, "simplif$1"], [/\bdelve into\b/gi, "look at"], [/\bnavigate\b/gi, "handle"], [/\blandscape\b/gi, "market"],
  [/\bunlock\b/gi, "get"], [/\bempower(s)?\b/gi, "help$1"], [/\bgame-changer\b/gi, "big help"], [/\bcomprehensive\b/gi, "full"],
  [/\b(Moreover|Furthermore|Additionally), /g, ""], [/\bIt's important to note that\s*/gi, ""], [/\bIn conclusion, /gi, ""], [/\bultimately\b/gi, ""],
];
const SIGNS: [RegExp, string][] = [
  [/\bIn today's\b|\bWhen it comes to\b|\bWhether you're\b/i, "Stock opener"],
  [/\b(seamless|crucial|leverag|robust|streamlin|delve|navigate|landscape|unlock|empower|game-changer|comprehensive)/i, "Stock AI word"],
  [/\b(Moreover|Furthermore|Additionally|In conclusion|It's important to note)\b/i, "Filler link word"],
  [/\b(not|doesn't|does not) (just|only) [^.]+, but\b/i, "“Not just … but”"],
];

export type AiSentence = { blockId: string; sentence: string; why: string; rewrite: string };

const split = (t: string) => t.split(/(?<=[.!?])\s+/).filter((x) => x.trim());
const rewrite = (s0: string) => {
  let s = s0; WORDS.forEach(([re, to]) => { s = s.replace(re, to); });
  s = s.replace(/\b(?:doesn't|does not) just (\w+) ([^,]+), but (?:it )?also (\w+)/i, "$1s $2 and $3").replace(/\bnot (just|only) ([^,]+), but (also )?/i, "$2 and ").replace(/\s{2,}/g, " ").trim();
  if (s.split(/\s+/).length > 30) { const i = s.indexOf(", and "); if (i > 0) s = `${s.slice(0, i)}. ${s.charAt(i + 6).toUpperCase()}${s.slice(i + 7)}`; }
  return s.charAt(0).toUpperCase() + s.slice(1);
};

export type Repeat = { blockId: string; sentence: string };
const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9 ]+/g, " ").replace(/\s+/g, " ").trim();
/** Sentences (5+ words) said again word for word, every copy after the first, in reading order. A paragraph pasted
 *  twice gives each of its sentences. */
export function repeatedText(blocks: Block[]): Repeat[] {
  const seen = new Set<string>(); const out: Repeat[] = [];
  for (const b of blocks) {
    if (b.kind !== "p" && b.kind !== "list" && b.kind !== "faq") continue;
    for (const s of split(b.text)) {
      const k = norm(s); if (k.split(" ").length < 5) continue;
      if (seen.has(k)) out.push({ blockId: b.id, sentence: s }); else seen.add(k);
    }
  }
  return out;
}

/** Sentences that read AI-written, and how human the draft reads overall (0–100). Repeated text caps it: one
 *  paragraph pasted five times is not "100% human". */
export function detectAi(blocks: Block[]): { human: number; flagged: AiSentence[]; repeated: Repeat[] } {
  const flagged: AiSentence[] = []; let total = 0;
  for (const b of blocks) {
    if (b.kind !== "p" && b.kind !== "list" && b.kind !== "faq") continue;
    for (const s of split(b.text)) {
      total++;
      const sign = SIGNS.find(([re]) => re.test(s));
      const long = s.split(/\s+/).length > 34;
      if (!sign && !long) continue;
      const r = rewrite(s); if (r === s) continue;
      flagged.push({ blockId: b.id, sentence: s, why: sign ? sign[1] : "Very long sentence", rewrite: r });
    }
  }
  const repeated = repeatedText(blocks);
  let human = total ? Math.max(0, Math.round(100 - (flagged.length / total) * 100 * 1.6)) : 100;
  if (repeated.length) human = Math.min(human, 70, Math.max(0, Math.round(100 - (repeated.length / Math.max(1, total)) * 150)));
  return { human, flagged, repeated };
}
