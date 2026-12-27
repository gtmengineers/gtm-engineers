// Pace.
// One choice moves every timing knob together: how tight the cut is, caption group size, zoom rhythm and strength, and
// how much of the video becomes graphics.
export type Pace = "fast" | "medium" | "relaxed";

export type PaceSpec = {
  label: string;
  hint: string;
  /** Longest pause kept inside speech (s); longer pauses are cut. */
  maxPause: number;
  /** Caption words per group: clamp the style's range into this. */
  words: [number, number];
  /** At most this many lines per caption group. */
  lines: 1 | 2;
  /** Seconds between punch-in zooms, and their strength. */
  punchEvery: number;
  punch: number;
  /** Zoom change at every cut, and the slow push inside a stretch. */
  jump: number;
  push: number;
  /** Share of the video given to full screens and splits, and the minimum gap between scenes (s). */
  sceneShare: number;
  sceneGap: number;
};

export const PACES: Record<Pace, PaceSpec> = {
  fast: {
    label: "Fast", hint: "Tight cuts, short punchy captions, frequent zooms and graphics. TikTok and Reels energy.",
    maxPause: 0.12, words: [2, 3], lines: 1, punchEvery: 3, punch: 0.16, jump: 0.12, push: 0.05, sceneShare: 0.4, sceneGap: 3,
  },
  medium: {
    label: "Medium", hint: "Clean cuts, readable captions, a zoom on key lines and a graphic for the big points. Works everywhere.",
    maxPause: 0.25, words: [3, 5], lines: 2, punchEvery: 5, punch: 0.13, jump: 0.1, push: 0.035, sceneShare: 0.3, sceneGap: 6,
  },
  relaxed: {
    label: "Relaxed", hint: "Natural pauses kept, longer captions, gentle zooms and only a few graphics. Calm LinkedIn thought leadership.",
    maxPause: 0.5, words: [4, 6], lines: 2, punchEvery: 9, punch: 0.08, jump: 0.06, push: 0.02, sceneShare: 0.2, sceneGap: 10,
  },
};

/** Caption word range for a style at a pace: the pace's range, kept inside what the style can show. */
export function paceWords(style: [number, number], pace: PaceSpec): [number, number] {
  const lo = Math.max(1, Math.min(style[1], pace.words[0]));
  const hi = Math.max(lo, Math.min(Math.max(style[1], pace.words[1]), pace.words[1]));
  return [lo, hi];
}
