// Spintax and the balanced picker. Sets are written as {a|b|c} (nesting allowed) or one version per line. Spin is
// resolved per person before Review, so the reviewer sees exactly what is sent. {{variables}} are literal.

/** Every version a set can produce, in order, at most `cap`. "{Hi|Hey} {{first_name}}," → ["Hi {{first_name}},", "Hey {{first_name}},"]. */
export function versions(src: string, cap = 200): string[] {
  const text = String(src ?? "").trim();
  if (!text) return [];
  // One version per line when there are no top-level braces spanning lines.
  if (text.includes("\n") && !/\{[^{}]*\n[^{}]*\}/.test(text.replace(/\{\{[^}]*\}\}/g, ""))) {
    const out: string[] = [];
    for (const line of text.split("\n").map((l) => l.trim()).filter(Boolean)) for (const v of versions(line, cap)) if (out.length < cap && !out.includes(v)) out.push(v);
    return out;
  }
  return [...new Set(expand(text, cap).map((v) => v.replace(/[ \t]+/g, " ").replace(/ ([,.?!;:])/g, "$1").trim()))].filter(Boolean).slice(0, cap);
}

/** Raw expansion: spaces inside alternatives are kept ("{ for you|}" adds " for you" or nothing). */
function expand(text: string, cap: number): string[] {
  let acc = [""];
  for (const p of parse(text)) {
    const opts = typeof p === "string" ? [p] : p.flatMap((alt) => expand(alt, cap));
    const next: string[] = [];
    for (const a of acc) for (const o of opts) { if (next.length >= cap) break; next.push(a + o); }
    acc = next;
  }
  return acc;
}

/** A {{variable}}: kept as text. "{{Hi|Hey} there|…}" is nested spin, not a variable. */
const VAR = /^\{\{\s*[A-Za-z_][A-Za-z0-9_]*\s*\}\}/;

/** Top-level pieces: literal strings and alternatives (each alternative still raw, so nesting recurses). */
function parse(s: string): (string | string[])[] {
  const out: (string | string[])[] = [];
  let lit = "";
  for (let i = 0; i < s.length; i++) {
    const vm = VAR.exec(s.slice(i));
    if (vm) { lit += vm[0]; i += vm[0].length - 1; continue; }
    if (s[i] === "{") {
      let depth = 0, j = i, cur = "", alts: string[] = [];
      for (; j < s.length; j++) {
        const vm2 = VAR.exec(s.slice(j));
        if (vm2) { cur += vm2[0]; j += vm2[0].length - 1; continue; }
        const ch = s[j];
        if (ch === "{") { depth++; if (depth === 1) continue; }
        else if (ch === "}") { depth--; if (depth === 0) break; }
        else if (ch === "|" && depth === 1) { alts.push(cur); cur = ""; continue; }
        cur += ch;
      }
      if (depth !== 0) { lit += s.slice(i); break; }       // Unbalanced: keep as text (the copy check flags it).
      alts.push(cur);
      if (lit) out.push(lit); lit = "";
      out.push(alts.length > 1 ? alts : [alts[0]!]);
      i = j;
      continue;
    }
    lit += s[i];
  }
  if (lit) out.push(lit);
  return out;
}

/** True when the text still has spin in it ({a|b}). */
export const hasSpin = (s: string) => /\{(?!\{)[^{}]*\|[^{}]*\}/.test(String(s ?? "").replace(/\{\{[^}]*\}\}/g, ""));

function hash(s: string) { let x = 2166136261; for (let i = 0; i < s.length; i++) { x ^= s.charCodeAt(i); x = Math.imul(x, 16777619); } return x >>> 0; }

/**
 * Least-used first, so every version gets its fair share; ties broken by a hash of the seed so parts don't move in
 * lockstep (CTA 1 always with PS 1). Mutates `counts`.
 */
export function pickBalanced(n: number, counts: number[], seed: string): number {
  if (n <= 0) return -1;
  while (counts.length < n) counts.push(0);
  const min = Math.min(...counts.slice(0, n));
  const tied = []; for (let i = 0; i < n; i++) if (counts[i] === min) tied.push(i);
  const i = tied[hash(seed) % tied.length]!;
  counts[i]!++;
  return i;
}

export const PARTS = ["subject", "greeting", "cta", "signoff", "ps", "optout", "followup"] as const;
export type Part = (typeof PARTS)[number];
export type Sets = Partial<Record<Part, string>>;
export type Picks = Partial<Record<Part, number>>;
export const PART_LABEL: Record<Part, string> = { subject: "Subject", greeting: "Greeting", cta: "Ask", signoff: "Sign-off", ps: "PS", optout: "Opt-out line", followup: "Follow-up" };
/** Fewest versions per part (subjects 5–10, other repeated parts 4–8; 5+ keeps any sentence under 20% of a day). */
export const MIN_VERSIONS: Record<Part, number> = { subject: 5, greeting: 3, cta: 5, signoff: 3, ps: 5, optout: 5, followup: 5 };

/** Running counts per part for one variant, from picks already made. */
export function countPicks(all: Picks[]): Record<Part, number[]> {
  const c = Object.fromEntries(PARTS.map((p) => [p, [] as number[]])) as Record<Part, number[]>;
  for (const pk of all) for (const p of PARTS) { const i = pk[p]; if (typeof i === "number" && i >= 0) { while (c[p].length <= i) c[p].push(0); c[p][i]!++; } }
  return c;
}

/** One person's picks across every part of a variant, balanced against what's been picked so far (mutates counts). */
export function pickAll(sets: Sets, counts: Record<Part, number[]>, seed: string): Picks {
  const out: Picks = {};
  for (const p of PARTS) { const n = versions(sets[p] ?? "").length; if (n) out[p] = pickBalanced(n, counts[p], `${seed}:${p}`); }
  return out;
}

/** The chosen version of each part. */
export function resolve(sets: Sets, picks: Picks): Record<Part, string> {
  return Object.fromEntries(PARTS.map((p) => [p, picks[p] === undefined ? "" : versions(sets[p] ?? "")[picks[p]!] ?? ""])) as Record<Part, string>;
}

/** Balanced variant for the next person: the variant with the fewest people so far (ties by seed). */
export function pickVariant(keys: string[], used: Record<string, number>, seed: string): string {
  const counts = keys.map((k) => used[k] ?? 0);
  const i = pickBalanced(keys.length, counts, seed);
  const k = keys[i]!; used[k] = (used[k] ?? 0) + 1;
  return k;
}
