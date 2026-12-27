// Recreate a video ad. Pure types, shared by the engine (video/ad.ts), the
// server (pipeline/ads/recreate.ts) and the screens. One folder per ad under .ad-jobs/<company>/<id>:
//   job.json     the customer's choices (written by the app)
//   status.json  where the engine is (written by the engine)
//   board.json   the reference's storyboard, measured (shots, timing, who speaks, caption look, music)
//   shots.json   the takes made for each shot
//   final.mp4    the finished ad
// The reference video itself is never kept: only what we measured and one still per shot.
import type { Recipe } from "./recipe";

export type ShotKind = "presenter" | "product" | "broll" | "text" | "end";
/** Who speaks over the shot: a person on camera, a voice over the picture, or nobody. */
export type Voice = "camera" | "over" | "none";

export type BoardShot = {
  i: number; from: number; to: number; kind: ShotKind; voice: Voice;
  /** What the shot shows, in plain words, no brand names (from one frame). */
  seen: string;
  /** The reference's words in this shot (for rhythm only; never reused). */
  said: string; words: number;
  /** Words on screen in the reference (a text card's line). */
  onScreen: string;
};
export type Board = {
  duration: number; width: number; height: number; shots: BoardShot[];
  captions: Recipe["captions"]; music: boolean; hook: Recipe["hook"];
};

export type ShotHow = "ai" | "upload" | "graphic";
/** The customer's plan for one shot. `line` is spoken; `big`/`small` are a graphic's words; `scene` is what to show. */
export type ShotPlan = {
  i: number; how: ShotHow; line: string; scene: string; big?: string; small?: string;
  /** A picture to build the AI shot from (their product), a file in the folder. */
  photo?: string;
  /** Their own clip for this shot, a file in the folder. */
  upload?: string;
  /** The take used (index into shots.json takes). */
  pick?: number;
};

export type Take = { state: "making" | "ready" | "failed"; file?: string; error?: string; usd?: number };
export type ShotState = { i: number; takes: Take[] };

export type Closeness = { key: string; ok: boolean; label: string; text: string };

export type AdJob = {
  id: string; companyId: string; name: string; createdAt: string;
  /** The Ad library ad recreated: its id, company and the video's file key. */
  refAdId: string; refCompany: string; refVideo: string;
  /** About the customer's ad. */
  product: string; brief: string; cta: string; url: string;
  /** One description reused in every presenter shot, so it's the same person. */
  presenter: string;
  /** Narrator for voice-over shots. */
  narrator: string;
  captions: string; music: "like" | "calm" | "none"; brand?: string;
  shots: ShotPlan[] | null;
  /** Who wrote the words: the customer's own AI, or the demo stand-in. */
  writtenBy?: "customer-ai" | "demo";
  /** Bumped each time the words are (re)written, so the screen takes the new ones. */
  writes?: number;
  /** Shots to (re)make on the next shoot, and how many takes each. */
  shoot?: number[]; takes?: number;
  /** How the AI shots were paid: our credits, or the customer's own account. */
  pay?: "credits" | "fal" | "higgsfield";
  chargeIds?: string[];
  approvedAt?: string;
  /** The approved ad in the app's file store (poster and video), for Approved creatives. */
  saved?: { key: string; video: string };
};

export type AdStage = "reading" | "board" | "writing" | "shooting" | "shots" | "assembling" | "ready" | "failed";
export type AdStatus = {
  stage: AdStage; step?: string; pct?: number; error?: string;
  failedStage?: "reading" | "writing" | "shooting" | "assembling";
  updatedAt: string; pid?: number;
  /** Bumped on every finished ad (cache-busts the player). */
  n?: number;
  close?: Closeness[];
  /** The finished ad's length. */
  seconds?: number;
};

/** 720p Seedance 2.5 on the gateway, per second (measured 14 Sep: 4,803 credits for 18 s); 4 s minimum per call. */
export const AI_USD_PER_SEC = 0.26683;
export const AI_RES = "720p";
/** Seconds generated for a shot this long (a little over, so the line fits; 4–15 s). */
export const genSeconds = (dur: number) => Math.max(4, Math.min(15, Math.ceil(dur + 0.4)));
export const shotUsd = (dur: number, takes: number) => Math.round(genSeconds(dur) * AI_USD_PER_SEC * takes * 100) / 100;
