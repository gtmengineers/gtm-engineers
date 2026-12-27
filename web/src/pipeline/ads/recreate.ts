// Types only, from pipeline/ads/recreate (the server code stays on the Rust server). Made by scripts/extract-types.mjs.
import type { ShotState, Board, AdStatus, AdJob } from "@/video/lib/adtypes";

export type RecreateView = { job: AdJob; status: AdStatus; board?: Board; shots?: ShotState[] };
