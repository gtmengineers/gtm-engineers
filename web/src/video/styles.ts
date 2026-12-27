// Caption styles. The menu follows the caption research (065-…/research-captions.md §C): 15 neutral-
// named styles covering the common looks of short-form caption tools, each built from HyperFrames caption techniques.
// A style is data; one engine (lib/captions.ts + the page runtime in lib/compose.ts) applies every rule to all of them.
// `brand` replaces the accent; scenes (cards, comparisons) keep using `panel`, `scene` and the accent.

export type FontSpec = { family: string; weights: number[]; italic?: boolean };

export type CaptionSpec = {
  /** Words per group [min, max] and lines per group. */
  words: [number, number];
  lines: 1 | 2;
  /** Characters per line (9:16 at these sizes fits ~24–28). */
  chars: number;
  family: string; weight: number; size: number; upper: boolean; tracking: string; lineHeight: number;
  color: string;
  /** Legibility: text-shadow, and an optional black stroke (em). */
  shadow: string; stroke?: number;
  /** How a group or word arrives. */
  anim: "fade-rise" | "crossfade" | "pop" | "wipe" | "weight" | "type" | "glide" | "pulse";
  /** What marks the word being spoken. */
  active: "none" | "color" | "box" | "weight";
  /** Upcoming words' opacity before they are spoken (follow-along); 1 = all visible at once. */
  dim: number;
  /** How the key word of a group is marked (at most one per group). */
  emphasis: "color" | "serif" | "marker" | "none";
  emphScale: number;
  /** Colour of a serif key word (default: the accent). */
  emphColor?: string;
  /** What sits behind the text: nothing, a pill/strip per group, or a text-sized scrim only when footage is bright. */
  bed: "none" | "pill" | "strip" | "auto-scrim" | "box" | "glass";
  blend?: "difference";
  /** Opening treatment for the first group (hook). */
  hook?: "single-word" | "layered-headline";
};

/** Words placed between the background and the cut-out speaker. */
export type EmbedSpec = { mode: "behind-word" | "backdrop-word"; family: string; weight: number; size: number; upper: boolean; color: string; opacity: number };

export type Panel = { bg: string; bg2: string; bg3: string; ink: string; inkSoft: string; grey: string; accentDeep: string; accentSoft: string; bad: string };

export type Style = {
  id: string;
  name: string;
  /** Hover text in the product: what it looks like and where it fits. */
  hint: string;
  defaultFor?: ("linkedin" | "tiktok" | "webinar")[];
  fonts: FontSpec[];
  accent: string;
  captions: CaptionSpec;
  embed?: EmbedSpec;
  /** Scene typography (cards, comparisons, end card). */
  scene: { sans: string; serif: string; serifItalic: boolean; serifWeight: number };
  panel: Panel;
  camera: { push: number; jump: number };
};

const PAPER: Panel = { bg: "#F4F2EE", bg2: "#F7F5F1", bg3: "#ECE9E3", ink: "#121214", inkSoft: "#3A3B40", grey: "#8A8F98", accentDeep: "#2F5BEA", accentSoft: "#E6EDFF", bad: "#E5484D" };
const SERIF: FontSpec = { family: "Instrument Serif", weights: [400], italic: true };
const SCENE = { sans: "Inter", serif: "Instrument Serif", serifItalic: true, serifWeight: 400 };
// Rule 11: white text on footage gets a soft two-layer shadow; bold styles add a stroke.
const SHADOW = "0 2px 4px rgba(0,0,0,.45), 0 4px 18px rgba(0,0,0,.45)";
const CAM = { push: 0.035, jump: 0.1 };

const base = (c: Partial<CaptionSpec>): CaptionSpec => ({
  words: [3, 5], lines: 2, chars: 26, family: "Inter", weight: 700, size: 60, upper: false, tracking: "-0.01em", lineHeight: 1.12,
  color: "#FFFFFF", shadow: SHADOW, anim: "fade-rise", active: "none", dim: 1, emphasis: "color", emphScale: 1, bed: "auto-scrim", ...c,
});
const style = (s: Omit<Style, "scene" | "panel" | "camera"> & Partial<Pick<Style, "panel" | "camera">>): Style =>
  ({ scene: SCENE, panel: PAPER, camera: CAM, ...s, fonts: [...s.fonts, SERIF, { family: "Inter", weights: [500, 600, 700] }] });

// 065. VEED's look: thin white serif or light sans with
// a soft shadow and no outline, words gliding or pulsing in as said, the key word in a gold serif italic, one giant
// serif word behind the speaker, a see-through grey box for the plain option, a frosted pill. Ten looks in that spirit,
// named our way; every caption rule (safe zone, under the chin, timing, contrast) still applies to all of them.
const SOFT = "0 1px 2px rgba(0,0,0,.35), 0 3px 16px rgba(0,0,0,.35)";
const GOLD = "#F2C94C";

export const STYLES: Record<string, Style> = {
  glide: style({
    id: "glide", name: "Glide", hint: "Elegant serif words that glide in as you say them; the key word in italic. Thought leadership.",
    defaultFor: ["linkedin"], fonts: [], accent: "#FFFFFF",
    captions: base({ words: [3, 5], family: "Instrument Serif", weight: 400, size: 74, tracking: "-0.005em", lineHeight: 1.02, shadow: SOFT, anim: "glide",
      emphasis: "serif", emphScale: 1.12, emphColor: "#FFFFFF", bed: "none" }),
  }),
  pulse: style({
    id: "pulse", name: "Pulse", hint: "Clean light words that pulse in one by one. Calm, modern, easy to follow.",
    fonts: [{ family: "Inter", weights: [400, 500] }], accent: "#FFFFFF",
    captions: base({ words: [2, 4], lines: 1, chars: 22, weight: 500, size: 64, tracking: "-0.02em", shadow: SOFT, anim: "pulse", emphasis: "none", bed: "none" }),
  }),
  "serif-behind": style({
    id: "serif-behind", name: "Serif Behind You", hint: "One giant serif word set behind you at the big moments, with a small serif line in front. Premium.",
    defaultFor: ["linkedin"], fonts: [], accent: "#FFFFFF",
    captions: base({ words: [3, 5], family: "Instrument Serif", weight: 400, size: 68, tracking: "-0.005em", lineHeight: 1.02, shadow: SOFT, anim: "glide", emphasis: "none", bed: "none" }),
    embed: { mode: "behind-word", family: "Instrument Serif", weight: 400, size: 330, upper: false, color: "#FFFFFF", opacity: 0.97 },
  }),
  "gold-italic": style({
    id: "gold-italic", name: "Gold Italic", hint: "Clean sans with the key word in a large gold serif italic. Stands out without shouting.",
    fonts: [{ family: "Inter", weights: [600] }], accent: GOLD,
    captions: base({ weight: 600, size: 58, tracking: "-0.02em", shadow: SOFT, anim: "fade-rise", emphasis: "serif", emphScale: 1.55, emphColor: GOLD, bed: "none" }),
  }),
  "basic-box": style({
    id: "basic-box", name: "Basic Box", hint: "Plain sentence-case text on a soft see-through grey box. Reads on anything, never distracts.",
    defaultFor: ["webinar"], fonts: [{ family: "Inter", weights: [500] }], accent: "#FFFFFF",
    captions: base({ words: [4, 7], weight: 500, size: 50, tracking: "-0.01em", shadow: "none", anim: "crossfade", emphasis: "none", bed: "box" }),
  }),
  glass: style({
    id: "glass", name: "Glass", hint: "Words on a frosted glass pill; the spoken word lights up in your color.",
    fonts: [{ family: "DM Sans", weights: [600] }], accent: "#9CC3FF",
    captions: base({ family: "DM Sans", weight: 600, size: 54, shadow: "0 1px 2px rgba(0,0,0,.25)", anim: "crossfade", active: "color", emphasis: "none", bed: "glass" }),
  }),
  handwritten: style({
    id: "handwritten", name: "Handwritten", hint: "Friendly handwriting, the key word in your color. Personal, founder-to-camera.",
    fonts: [{ family: "Caveat", weights: [700] }], accent: GOLD,
    captions: base({ words: [3, 5], chars: 24, family: "Caveat", weight: 700, size: 84, tracking: "0", lineHeight: 0.98, shadow: SOFT, anim: "glide", emphasis: "color", bed: "none" }),
  }),
  terminal: style({
    id: "terminal", name: "Terminal", hint: "Monospace text typed out on a dark strip. Developer tools and APIs.",
    fonts: [{ family: "JetBrains Mono", weights: [600] }], accent: "#3DDC84",
    captions: base({ chars: 24, family: "JetBrains Mono", weight: 600, size: 46, tracking: "0", anim: "type", shadow: "none", bed: "strip" }),
  }),
  "clean-bold": style({
    id: "clean-bold", name: "Clean Bold", hint: "White bold sentence case, key word in your color. The safe choice anywhere.",
    defaultFor: ["linkedin"], fonts: [{ family: "Inter", weights: [700, 800] }], accent: "#5B8CFF",
    captions: base({}),
  }),
  "word-box": style({
    id: "word-box", name: "Word Box", hint: "The spoken word sits on a box in your color. Punchy, made for TikTok and Reels.",
    defaultFor: ["tiktok"], fonts: [{ family: "Inter", weights: [800] }], accent: "#FF4F1F",
    captions: base({ words: [2, 4], lines: 1, chars: 22, weight: 800, size: 68, anim: "pop", active: "box", emphasis: "none", bed: "none" }),
  }),
};

/** The brand colour replaces the accent. Contrast is checked where the accent is used as a box or text (see contrast). */
export function withBrand(s: Style, brand?: string): Style {
  if (!brand) return s;
  return { ...structuredClone(s), accent: brand };
}

// ── Contrast (rule 69: accent ≥ 3:1 against its ground, text on a box ≥ 4.5:1) ─────────────────────────────────────
const lin = (c: number) => { c /= 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; };
export function luminance(hex: string) {
  const n = parseInt(hex.replace("#", ""), 16);
  return 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255);
}
export const contrast = (a: string, b: string) => { const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
/** Ink for text sitting on an accent box: white or near-black, whichever reads better. */
export const inkOn = (bg: string) => (contrast("#FFFFFF", bg) >= contrast("#111111", bg) ? "#FFFFFF" : "#111111");
