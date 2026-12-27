// Types only, from video/lib/recipe (the server code stays on the Rust server). Made by scripts/extract-types.mjs.
import type { Pace } from "./pace";

export type Graphics = "none" | "few" | "plenty";

export type Zooms = "none" | "rare" | "gentle" | "strong";

export type Hook = "question" | "number" | "claim" | "story" | "other";

export type CaptionSeen = {
  present: boolean; position: "top" | "middle" | "bottom"; letters: "upper" | "sentence";
  font: "serif" | "sans" | "mono" | "handwritten"; weight: "light" | "regular" | "bold" | "heavy";
  bed: "none" | "dark-pill" | "grey-box" | "glass" | "strip"; highlight: "none" | "colour" | "word-box" | "italic-serif" | "underline";
  words: "1-2" | "3-5" | "6+"; behind: boolean;
};

export type Recipe = {
  duration: number;
  pace: { id: Pace; shotAvg: number; pauseP90: number; why: string };
  captions: { style: string; seen: CaptionSeen | null; why: string };
  zooms: { level: Zooms; every: number | null; why: string };
  graphics: { level: Graphics; share: number; why: string };
  hook: { kind: Hook; line: string; why: string };
  sound: { music: boolean; why: string };
  /** The kinds of moments it uses, mapped to the editor's effects: share = part of the sampled
   *  moments that show it. Read from frames, never kept. */
  moments?: { id: string; label: string; share: number }[];
};
