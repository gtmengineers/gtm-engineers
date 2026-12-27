// Types only, from pipeline/video/jobs (the server code stays on the Rust server). Made by scripts/extract-types.mjs.
import type { WebinarClips, Moment, Prep, VideoStatus, VideoJob } from "@/video/lib/jobtypes";
import type { Recipe } from "@/video/lib/recipe";

export type JobView = { job: VideoJob; status: VideoStatus; prep?: Prep; moments?: Moment[]; recipe?: Recipe; clips?: WebinarClips; children?: JobView[];
  /** Editor v2: the storyboard the customer's Claude wrote. */
  board?: import("@/video/v2/kit").Board };
