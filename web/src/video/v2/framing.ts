// The framing check: how the clip was filmed, measured from the brief's face boxes (1080×1920 after
// the vertical crop). The reel's look depends on it: the speaker filmed wide, with room above the head, no cutaways.
// Never blocks the edit; the kit makes room on its own (a softer look). It tells the customer what we did and how to
// film the next one.
import type { Brief } from "./brief";

export type Framing = {
  verdict: "good" | "ok" | "tight";
  headroom: number;      // px from the top of the frame to the top of the head (median)
  faceShare: number;     // face width / frame width (median)
  offScreen: number;     // share of the clip with no face (cutaways, b-roll, out of frame)
  sourceH?: number;      // the source's short side, when known
  notes: { key: "headroom" | "close" | "cutaways" | "resolution"; text: string }[];
};

const median = (xs: number[]) => (xs.length ? [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)] : 0);

export function framingOf(brief: Brief, source?: { w: number; h: number }): Framing {
  const boxes = brief.faces.map((f) => f.box).filter((b): b is [number, number, number, number] => !!b);
  const headroom = Math.round(median(boxes.map(([, y, , h]) => y - h * 0.28)));
  const faceShare = Math.round(median(boxes.map(([, , w]) => w / 1080)) * 100) / 100;
  const offScreen = brief.faces.length ? Math.round((1 - boxes.length / brief.faces.length) * 100) / 100 : 0;
  const short = source ? Math.min(source.w, source.h) : undefined;
  const notes: Framing["notes"] = [];
  let score = 0; // 0 good · 1 ok · 2 tight
  if (headroom < 180) { notes.push({ key: "headroom", text: "Little room above your head. We zoom out a little over a soft copy of your room to make space for the words." }); score = Math.max(score, headroom < 60 ? 2 : 1); }
  if (faceShare > 0.5) { notes.push({ key: "close", text: "Filmed close. Words behind your head need room either side, so some become big type instead." }); score = Math.max(score, faceShare > 0.6 ? 2 : 1); }
  if (offScreen > 0.12) { notes.push({ key: "cutaways", text: `You're off screen for ${Math.round(offScreen * 100)}% of the clip (cutaways or b-roll). Those parts get full cards where they can.` }); score = Math.max(score, 1); }
  if (short && short < 1080) { notes.push({ key: "resolution", text: `Filmed at ${short}p. Zooms and cut-outs look softer below 1080p; 4K is best.` }); score = Math.max(score, 1); }
  return { verdict: (["good", "ok", "tight"] as const)[score], headroom, faceShare, offScreen, sourceH: short, notes };
}
