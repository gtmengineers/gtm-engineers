// Editor v2 kit (video/v2/kit.ts): the storyboard Claude writes (types), the brand and font sets, a text style as CSS,
// and which moments need the speaker cut out.
import type { Brief } from "./brief";

// ── The storyboard: what Claude writes ─────────────────────────────────────────────────────────────────────────────
/** Word indexes refer to brief.words. */
export type Line = { text: string; font?: "sans" | "serif" | "italic" | "mono"; tone?: "paper" | "gold" | "dim"; at?: number };
export type Piece =
  | { kind: "type"; lines: Line[]; word?: boolean }                   // big type (panel or top); word = a behind word that couldn't go behind
  | { kind: "chat"; label?: string; text: string; at: number; send?: boolean }
  | { kind: "pill"; text: string; at: number; check?: boolean }
  | { kind: "image"; src: string; at: number }                       // a full-screen picture (an AI picture hook), slow push-in
  | { kind: "tiles"; items: string[]; at: number; strike?: boolean }
  | { kind: "chips"; items: string[]; at: number }                    // numbered or short chips in a row
  | { kind: "file"; name: string; meta?: string; at: number; stamp?: string }
  | { kind: "clock"; value: string; label?: string; at: number }
  | { kind: "masthead"; title: string; kicker?: string; at: number; behind?: boolean; barcode?: string }
  | { kind: "cards"; frames: number[]; at: number; label?: string }    // stills from the video at these seconds
  | { kind: "comments"; items: { who: string; text: string }[]; at: number }
  | { kind: "viewfinder"; at: number; rec?: string }
  | { kind: "follow"; name: string; line: string; at: number }
  | { kind: "cta"; text: string; at: number }
  | { kind: "grade"; to: "natural" | "warm" | "moody" | "flashback"; at: number }
  /** A library piece (video/v2/pieces/<name>.html) with its variables; it stays until the shot ends. */
  | { kind: "use"; name: string; vars?: Record<string, string>; at: number }
  /** A big word behind the speaker's head (needs the cut-out); optional small line in front, above it. */
  | { kind: "behind"; text: string; small?: string; font?: "serif" | "sans"; at: number };
export type Shot = {
  /** For a full-screen moment: Claude's one-line brief for the motion graphic it builds for it. */
  anim?: string;
  /** First and last word of the shot. */
  from: number; to: number;
  /** full = the speaker, pieces in the free space; split = brand panel on top, speaker moved down; takeover = brand
   *  background only. */
  /** isolate = the room turns brand ink, only the speaker (cut-out) stays: the reel's hook. */
  stage: "full" | "split" | "takeover" | "isolate";
  camera?: "hold" | "punch" | "push";
  /** Fake camera angles from one clip: a hard reframe for the whole shot (step 3). */
  angle?: "wide" | "mid" | "close" | "tight";
  /** How this shot comes in. */
  transition?: "cut" | "blur" | "whip" | "dip";
  /** On a takeover: the speaker stays in a small window ("corner"), or the whole video shrinks into a phone ("phone"). */
  pip?: "corner" | "phone";
  /** Word to punch in on (camera "punch"). */
  punchAt?: number;
  pieces: Piece[];
  captions?: boolean;
  /** What the customer reads on the storyboard (his format): one plain sentence, then bullets and the three rows. */
  note: string;
  /** What the line does: graphic roles get pieces; story / aside / promise stay on the face. */
  role?: "hook" | "claim" | "number" | "proof" | "concept" | "turn" | "cta" | "story" | "aside" | "promise";
  bullets?: string[];
  /** Words stressed and how ("five tips (heavy sans)"). */
  emphasis?: string;
  /** The one word in gold; the captions put it in gold too. */
  gold?: string;
  /** The sound on this beat in words ("whoosh on the panel, pop per chip"). */
  sound?: string;
  /** Locked beats are left alone by whole-video changes. */
  locked?: boolean;
  /** The storyboard's section this shot belongs to ("Hook", "Proof: Jack"). */
  section?: string;
  /** The customer's text style for this shot's big words (overrides the look's text style). */
  text?: TextStyle;
};
/** Text styling at CapCut level, for captions and a shot's words. Sizes in px at 1080 wide. */
export type TextStyle = {
  font?: string; weight?: number; italic?: boolean; size?: number; color?: string; active?: string;
  stroke?: number; strokeColor?: string; shadow?: number; bg?: "none" | "box" | "pill" | "word"; bgColor?: string; bgOpacity?: number;
  tracking?: number; leading?: number; upper?: boolean; y?: number; words?: number; anim?: "fade" | "pop" | "rise" | "none";
};
/** The whole video's look: font set, colours, caption style, default words style. */
export type Look = { fonts?: FontSetId; palette?: Partial<Pick<Brand, "ink" | "paper" | "gold" | "dim">>; captions?: TextStyle; text?: TextStyle ; /** Sound effects for the whole video: on (default), softer (about half as loud), or off. No music. */ sounds?: "on" | "softer" | "off" };
export type Board = { title: string; grade?: "natural" | "warm" | "moody"; shots: Shot[];
  /** The sound plan in one line (the storyboard's mono line): music bed, drops, risers. */
  score?: string;
  /** Claude's direction for the whole video, decided before the shots. */
  rhythm?: string;
  /** Claude's direction in plain words for the customer. */
  direction?: string;
  /** A caption-style piece from the library (slot "caption"); empty = the kit's own serif-on-ink captions. */
  captionStyle?: string;
  /** The customer's look (fonts, colours, captions, words). */
  look?: Look };
export type Brand = { ink: string; paper: string; gold: string; dim: string; name: string; fonts?: FontSetId };

/** Font sets: which families fill the kit's four slots. All Google Fonts (OFL). */
export type FontSetId = "reel" | "clean" | "editorial" | "bold" | "tech";
type Fam = { family: string; weights: number[]; italic?: boolean };
export const FONT_SETS: Record<FontSetId, { label: string; sans: string; display: string; serif: string; mono: string; load: Fam[] }> = {
  reel: { label: "Reel mix", sans: "Inter", display: "Bodoni Moda", serif: "Instrument Serif", mono: "JetBrains Mono",
    load: [{ family: "Inter", weights: [500, 600, 800, 900] }, { family: "Bodoni Moda", weights: [400, 500] }, { family: "Bodoni Moda", weights: [400], italic: true }, { family: "Instrument Serif", weights: [400] }, { family: "Instrument Serif", weights: [400], italic: true }, { family: "JetBrains Mono", weights: [500, 600] }] },
  clean: { label: "Clean", sans: "Inter Tight", display: "Inter Tight", serif: "Inter Tight", mono: "JetBrains Mono",
    load: [{ family: "Inter Tight", weights: [500, 600, 800, 900] }, { family: "Inter Tight", weights: [500, 600], italic: true }, { family: "JetBrains Mono", weights: [500, 600] }] },
  editorial: { label: "Editorial", sans: "DM Sans", display: "Playfair Display", serif: "Playfair Display", mono: "DM Mono",
    load: [{ family: "DM Sans", weights: [500, 600, 800, 900] }, { family: "Playfair Display", weights: [500, 700] }, { family: "Playfair Display", weights: [400, 500], italic: true }, { family: "DM Mono", weights: [500] }] },
  bold: { label: "Bold", sans: "Archivo", display: "Anton", serif: "DM Serif Display", mono: "JetBrains Mono",
    load: [{ family: "Archivo", weights: [600, 800, 900] }, { family: "Anton", weights: [400] }, { family: "DM Serif Display", weights: [400] }, { family: "DM Serif Display", weights: [400], italic: true }, { family: "JetBrains Mono", weights: [500, 600] }] },
  tech: { label: "Tech", sans: "Space Grotesk", display: "Space Grotesk", serif: "Newsreader", mono: "IBM Plex Mono",
    load: [{ family: "Space Grotesk", weights: [500, 600, 700] }, { family: "Newsreader", weights: [500] }, { family: "Newsreader", weights: [500], italic: true }, { family: "IBM Plex Mono", weights: [500, 600] }] },
};

export const DEFAULT_BRAND: Brand = { ink: "#1F3A2E", paper: "#F2EEE3", gold: "#C9A45C", dim: "#86A592", name: "" };

/** The company's brand colour as the video's palette: it becomes the backgrounds ("ink"), deepened
 *  if it's too light to carry light text; paper and the accent stay warm neutrals that sit with any hue. */
export function brandFrom(hex?: string): Brand {
  if (!hex || !/^#[0-9a-f]{6}$/i.test(hex)) return DEFAULT_BRAND;
  let [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  const lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  if (lum > 0.2) { const k = 0.2 / lum; [r, g, b] = [r, g, b].map((x) => Math.round(x * k)); }
  const h = (x: number) => x.toString(16).padStart(2, "0");
  const mix = (x: number, y: number, t: number) => Math.round(x + (y - x) * t);
  const paper = [0xf2, 0xee, 0xe3];
  return { ink: `#${h(r)}${h(g)}${h(b)}`, paper: "#F2EEE3", gold: "#C9A45C", dim: `#${h(mix(r, paper[0], 0.45))}${h(mix(g, paper[1], 0.45))}${h(mix(b, paper[2], 0.45))}`, name: "" };
}

/** The moments that need the speaker cut out (hook shots, words and mastheads behind the head), padded and merged. */
export const hexA = (hex: string, a: number) => { const m = /^#?([0-9a-f]{6})$/i.exec(hex || ""); if (!m) return hex; const n = parseInt(m[1], 16); return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${a})`; };
/** CSS declarations for a text style (only what's set, so the kit's defaults stay otherwise). */
export function textDecl(t: TextStyle | undefined, o: { box?: boolean } = {}): string {
  if (!t) return "";
  const d: string[] = [];
  if (t.font) d.push(`font-family:'${t.font.replace(/["']/g, "")}'`);
  if (t.weight) d.push(`font-weight:${t.weight}`);
  if (t.italic != null) d.push(`font-style:${t.italic ? "italic" : "normal"}`);
  if (t.size) d.push(`font-size:${Math.round(t.size)}px`);
  if (t.color) d.push(`color:${t.color}`);
  if (t.tracking != null) d.push(`letter-spacing:${t.tracking}em`);
  if (t.leading) d.push(`line-height:${t.leading}`);
  if (t.upper != null) d.push(`text-transform:${t.upper ? "uppercase" : "none"}`);
  if (t.stroke) d.push(`-webkit-text-stroke:${t.stroke}px ${t.strokeColor ?? "#000"}`, "paint-order:stroke fill");
  if (t.shadow != null) d.push(t.shadow > 0 ? `text-shadow:0 ${Math.round(3 + 5 * t.shadow)}px ${Math.round(8 + 24 * t.shadow)}px rgba(0,0,0,${(0.25 + 0.5 * t.shadow).toFixed(2)})` : "text-shadow:none");
  if (o.box && t.bg) {
    if (t.bg === "none" || t.bg === "word") d.push("background:transparent", "box-shadow:none");
    else d.push(`background:${hexA(t.bgColor ?? "#000000", t.bgOpacity ?? 1)}`, `border-radius:${t.bg === "pill" ? "999px" : "10px"}`, "padding:.08em .4em .14em");
  }
  return d.join(";");
}

export function cutoutRanges(board: Board, brief: Brief): [number, number][] {
  const W = brief.words, t = (i: number | undefined, d: number) => (i != null && W[i] ? W[i].s : d);
  const out: [number, number][] = [];
  board.shots.forEach((sh, n) => {
    const a = n === 0 ? 0 : t(sh.from, 0) - 0.06, b = board.shots[n + 1] ? t(board.shots[n + 1].from, brief.duration) - 0.06 : brief.duration;
    if (sh.stage === "isolate") out.push([a, b]);
    for (const p of sh.pieces) if (p.kind === "behind" || (p.kind === "masthead" && p.behind)) out.push([t(p.at, a) - 0.15, b]);
  });
  const m: [number, number][] = [];
  for (const [a, b] of out.map(([a, b]) => [Math.max(0, a - 0.2), Math.min(brief.duration, b + 0.2)] as [number, number]).sort((x, y) => x[0] - y[0])) {
    if (m.length && a <= m[m.length - 1][1] + 0.3) m[m.length - 1][1] = Math.max(m[m.length - 1][1], b); else m.push([a, b]);
  }
  return m.map(([a, b]) => [Math.round(a * 1000) / 1000, Math.round(b * 1000) / 1000]);
}
