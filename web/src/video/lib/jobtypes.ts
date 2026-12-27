// Talking-head video job (065). Pure types, shared by the engine, the API and the screens.
// A job is one folder: the upload, `job.json` (the customer's choices, written by the app), `status.json` (where the
// engine is, written by the engine), `prep.json` (the transcript with our suggested strikes), and the draft files.
import type { Pace } from "./pace";
import type { Graphics, Recipe, Zooms } from "./recipe";

export type SceneKind = "captions" | "versus" | "headline" | "quote" | "list" | "stat"
  // picked by the customer (or their Claude) on the storyboard, never automatically.
  | "tools" | "comment" | "videos" | "follow";

/** The sound on a shot: our automatic cues, none, or one effect on the shot's first word. */
export type SoundPick = "auto" | "none" | "whoosh" | "pop" | "drop" | "chime";
/** The picture's colour grade: applied to the whole finished video. */
export type Grade = "natural" | "warm" | "moody";
export type FieldKey = "left" | "right" | "big" | "small" | "value" | "label" | "text" | "who" | "name" | "line";

/** The customer's change to one sentence's moment. Keyed by the transcript index of the sentence's first word, so it
 *  survives a re-cut. Text fields replace what we took from the speaker's words. */
export type MomentChange = { type: SceneKind; sound?: SoundPick; tools?: string[]; /** Naming other companies on screen: the customer's yes. */ ok?: boolean }
  & Partial<Record<FieldKey, string>>;

/** Shot names on screen (storyboard and draft), shared with the server's change chips. */
export const SHOT_LABEL: Record<SceneKind, string> = {
  captions: "Captions only", versus: "This vs that", headline: "Half and half", quote: "Quote, full screen", list: "List", stat: "Big number",
  tools: "Crossed-out tools", comment: "Comment card", videos: "Your videos", follow: "Follow",
};
export const SOUND_LABEL: Record<SoundPick, string> = { auto: "Auto", none: "None", whoosh: "Whoosh", pop: "Pop", drop: "Drop", chime: "Chime" };
export const GRADE_LABEL: Record<Grade, string> = { natural: "Natural", warm: "Warm", moody: "Moody" };

/** What "Change it" and Undo restore. */
export type Snapshot = Pick<VideoJob, "pace" | "style" | "grade" | "capScale" | "moments" | "music" | "sfx">;

/** "Make it like this": the reference's recipe as applied, with the customer's changes. */
export type Look = { refId: string; refName: string; recipe: Recipe; zooms: Zooms; graphics: Graphics; target?: number;
  /** Kinds of moment from the reel the customer switched off (effect ids). */ off?: string[] };

export type VideoJob = {
  id: string;
  /** "ref": a reference video we only read the recipe from (deleted after reading). "webinar": a long recording we
   *  find clips in. Default: an edit (one talking-head video, or one clip of a webinar). */
  kind?: "edit" | "ref" | "webinar";
  /** A webinar clip: the webinar it came from. Made straight through to a draft (no script step). */
  parent?: string;
  auto?: boolean;
  /** Webinar: the customer's picks, by candidate id; `from`/`to` are sentence indexes after trimming. */
  picks?: Record<string, { keep: boolean; from?: number; to?: number }>;
  /** A reference given as a link. */
  url?: string;
  /** The reel's playable video file (resolved through treg for Instagram / TikTok links); downloaded, read, deleted. */
  mediaUrl?: string;
  /** "Make it like my last video": the earlier video whose mix of moments and look this one copies. */
  likeVideo?: string;
  look?: Look;
  companyId: string;
  name: string;
  createdAt: string;
  /** Upload file name inside the job folder; set once all pieces arrived. */
  source?: string;
  pace: Pace;
  style: string;
  brand?: string;
  topic?: string;
  /** Word indexes struck; null until the customer touches the script (then our suggestions are the starting point). */
  struck: number[] | null;
  /** Word index → corrected text. */
  fixes: Record<string, string>;
  moments: Record<string, MomentChange>;
  music: { on: boolean; level: number };
  sfx: boolean;
  /**: colour grade and caption size (1 = the style's own size). */
  grade?: Grade;
  capScale?: number;
  /** Before each "Change it", newest last (Undo pops one). */
  undo?: Snapshot[];
  /** The last change in short words, shown as chips. */
  said?: string[];
  approvedAt?: string;
  /** Editor v2: his workflow (storyboard right after upload); who uploaded (their Claude writes). */
  v2?: boolean;
  userId?: string;
};

export type Stage = "uploading" | "preparing" | "script" | "planning" | "storyboard" | "drafting" | "draft" | "reading" | "recipe" | "finding" | "pick" | "making" | "made" | "failed";

export type VideoStatus = {
  stage: Stage;
  step?: string;
  pct?: number;
  error?: string;
  /** Which stage failed, so "Try again" re-runs it. */
  failedStage?: "preparing" | "planning" | "drafting" | "reading" | "finding" | "making";
  updatedAt: string;
  pid?: number;
  /** Bumped on every finished draft (cache-busts the player). */
  draftN?: number;
  stats?: { before: number; after?: number; pauses?: number; retakes?: number; fillers?: number; cleaned?: boolean; behindWanted?: boolean; behindPlaced?: number; /** What the picture fix did ("brightened", "warm cast reduced"); empty = looked fine. */ picture?: string[] };
};

export type PrepWord = { i: number; w: string; s: number; e: number; p?: number; why?: "retake" | "filler" };
export type Prep = { duration: number; words: PrepWord[]; vertical: boolean; /** A shot shows a slide (webinar layout). */ slides?: boolean };

/** One row of "What happens when" on the draft screen: a sentence and what the video does on it. */
export type Moment = {
  key: string;
  t: number;
  text: string;
  type: SceneKind;
  zoom: boolean;
  /** The words on the graphic, editable. */
  fields: Partial<Record<FieldKey, string>>;
  tools?: string[];
  ok?: boolean;
  sound: SoundPick;
  /** The effect the automatic sound plays here (shown when sound is "auto"). */
  autoSound?: string;
  /** The customer's own shot couldn't be made (no words yet, no yes for names, too short): it stays on the speaker. */
  missing?: boolean;
  /** First and last moment are fixed (hook and sign-off stay on the speaker). */
  locked?: boolean;
  /** Transcript indexes of the sentence's words (to strike it from the draft screen). */
  words?: number[];
};

/** A webinar's clip candidate, as shown on "Pick clips". `a`/`b` are sentence indexes (first and last). */
export type ClipCandidate = { id: string; rank: number; a: number; b: number; from: number; to: number; seconds: number; text: string; why: string; needsSlide: boolean; hook: number };
export type WebSentence = { i: number; s: number; e: number; text: string };
export type WebinarClips = { duration: number; sentences: WebSentence[]; candidates: ClipCandidate[] };
