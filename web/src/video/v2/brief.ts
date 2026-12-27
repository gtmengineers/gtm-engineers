// Types only, from video/v2/brief (the server code stays on the Rust server). Made by scripts/extract-types.mjs.
import type { SAFE, CAPTION_BOX } from "../lib/safe";

export type BriefWord = { i: number; w: string; s: number; e: number; src?: number };

export type BriefSentence = { n: number; s: number; e: number; text: string; words: number[] };

/** Face box (x, y, w, h in 1080×1920) sampled every 0.5 s. */
export type BriefFace = { t: number; box: [number, number, number, number] | null };

export type Brief = {
  duration: number; frame: { w: 1080; h: 1920 }; safe: typeof SAFE; captionBox: typeof CAPTION_BOX;
  words: BriefWord[]; sentences: BriefSentence[]; faces: BriefFace[]; cut: string; topic?: string;
};
