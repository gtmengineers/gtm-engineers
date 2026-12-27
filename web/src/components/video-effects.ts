// The effects a customer can pick for a shot: the reel's moves and the library pieces, in plain
// words. `ask` is what we tell their Claude ("use this effect here, with words from my line"); `preview` is a short
// loop in /video/fx (the named ones) or a still in /video/fx/lib (every other library piece).
export type Effect = { id: string; group: string; name: string; hint: string; ask: string; video?: boolean };

const kit = (id: string, group: string, name: string, hint: string, ask: string): Effect => ({ id, group, name, hint, ask, video: true });
const lib = (piece: string, group: string, name: string, hint: string): Effect => ({ id: piece, group, name, hint, ask: `the library piece "${piece}"`, video: true });

export const EFFECTS: Effect[] = [
  kit("k-behind", "From the reference", "Word behind your head", "A key word, big, behind you", `a "behind" word: one key word from my line behind my head`),
  kit("k-masthead", "From the reference", "Magazine cover", "Your topic as a cover title", `a "masthead" (magazine cover title from my line, behind my head if it fits)`),
  kit("k-tiles", "From the reference", "Crossed-out tiles", "Things you don't need, struck out", `"tiles" for the things I say I don't need, struck out`),
  lib("icons-fall", "From the reference", "Icons fall away", "Struck out, then they drop"),
  lib("timecode", "From the reference", "Running timecode", "For 'a single second', 'one take'"),
  lib("editor-timeline", "From the reference", "Editor timeline", "A timeline that becomes a drop zone"),
  lib("raw-take-card", "From the reference", "Raw take, BAD TAKE", "Your raw clip with tape stickers"),
  lib("flip-countdown", "From the reference", "Flip countdown", "A number flipping from one value to another"),
  lib("storyboard-doc", "From the reference", "Storyboard page", "A plan scrolls, then zooms in"),
  lib("chapter-card", "From the reference", "Chapter card", "A video card with its chapters"),
  lib("comment-cta", "From the reference", "Comment, heart, reply", "Your comment-a-keyword ask"),
  lib("word-pop-line", "From the reference", "Word by word", "Pops word by word, ending on the point"),
  kit("k-phone", "From the reference", "Video in a phone", "This video shrinks into a phone", `a "takeover" with pip "phone" (the video shrinks into a phone) and a short label from my line`),
  kit("k-moody", "From the reference", "Colors change on a word", "Moody, warm or back", `a "grade" change on the key word`),
  kit("k-chat", "From the reference", "Chat box types your line", "Typed, then sent", `a "chat" box typing a short version of my line`),
  lib("chat-thread", "From the reference", "Chat with a reply", "A message, then the answer"),
  lib("follow-card", "From the reference", "Follow card", "Your handle, then Following"),
  lib("count-up", "Numbers", "Count-up", "Counts up as you say it"),
  lib("slot-machine-roll", "Numbers", "Slot roll", "Spins and lands on the number"),
  lib("number-wheel", "Numbers", "Number wheel", "Digits roll like a scoreboard"),
  lib("gloss-sweep", "Numbers", "Milestone badge", "A shiny badge for a result"),
  lib("comparison-split", "Numbers", "Two stats side by side", "Two numbers you say"),
  lib("svg-stroke-trace", "Numbers", "Rising line", "A line chart draws itself"),
  kit("k-room", "Words", "Big words above you", "Two or three words, stacked", `big "type": 1–3 words from my line, stacked, the key word in gold`),
  lib("headline-slam", "Words", "Headline slam", "A bold line slams in"),
  lib("kinetic-type-swap", "Words", "Type swap", "Words swap in place"),
  lib("line-by-line-slide", "Words", "Lines slide in", "Short lines, one by one"),
  lib("strikethrough-replace", "Words", "Strike and replace", "Old idea struck, new one in"),
  { id: "pill", group: "Words", name: "Pill", hint: "A short result with a check", ask: `a "pill" with a short result from my line` },
  lib("lt-mask-reveal", "Proof and people", "Name card", "A person's name and role"),
  kit("k-cards", "Proof and people", "Your clips as cards", "Stills of you float in", `"cards" with stills of this video`),
  kit("k-chips", "Proof and people", "Numbered chips", "01 02 03 for steps or days", `numbered "chips"`),
  lib("whiteboard-ink", "Proof and people", "Quick sketch", "A simple flow draws itself"),
  lib("grade-split-reveal", "Proof and people", "Before / after wipe", "A line wipes across"),
];

const STILL_ONLY = new Set(["k-chat", "pill"]);
export const preview = (e: { id: string; video?: boolean }) => (STILL_ONLY.has(e.id) ? { poster: `/video/fx/${e.id}.jpg` } : e.video ? { video: `/video/fx/${e.id}.mp4`, poster: `/video/fx/${e.id}.jpg` } : { poster: `/video/fx/lib/${e.id}.jpg` });

/** Every other library piece, named from its file, for the "All effects" group. */
export function libraryEffects(lib: { name: string; use: string; slot: string }[]): Effect[] {
  const named = new Set(EFFECTS.map((e) => e.id));
  return lib.filter((l) => !named.has(l.name)).map((l) => ({ id: l.name, group: "All effects", name: l.name.replace(/-/g, " ").replace(/^./, (c) => c.toUpperCase()), hint: l.use.split(/[.;:]/)[0].slice(0, 70), ask: `the library piece "${l.name}"` }));
}

/** Starting points for the text inspector (the customer can change every value). */
export const TEXT_PRESETS: { name: string; style: Record<string, unknown> }[] = [
  { name: "Reel serif", style: { font: "Instrument Serif", weight: 400, size: 58, color: "#F2EEE3", bg: "box", bgOpacity: 1, words: 4, anim: "rise" } },
  { name: "Bold yellow pop", style: { font: "Montserrat", weight: 800, size: 64, color: "#FFFFFF", active: "#FFD23F", stroke: 7, strokeColor: "#000000", upper: true, bg: "none", shadow: 0.6, words: 3, anim: "pop" } },
  { name: "Clean white", style: { font: "Inter", weight: 700, size: 56, color: "#FFFFFF", bg: "none", shadow: 0.8, words: 4, anim: "fade" } },
  { name: "Pill karaoke", style: { font: "Poppins", weight: 700, size: 54, color: "#111111", active: "#7C3AED", bg: "pill", bgColor: "#FFFFFF", bgOpacity: 0.95, words: 4, anim: "rise" } },
  { name: "Boxed per word", style: { font: "Archivo", weight: 800, size: 58, color: "#FFFFFF", upper: true, bg: "word", bgOpacity: 1, words: 3, anim: "pop" } },
  { name: "Editorial", style: { font: "Playfair Display", weight: 500, italic: true, size: 60, color: "#FFFFFF", bg: "none", shadow: 0.7, words: 5, anim: "fade" } },
];
