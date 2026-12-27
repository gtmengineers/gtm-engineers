// Competitor watching and reading: defaults and limits.
import type { State, WatchSettings } from "../types";
import { now } from "./state";

/** Competitor watching defaults: site and ads daily, the rest weekly; Monday email on. */
export const WATCH_DEFAULTS: WatchSettings = { freq: { Website: "Daily", "Google Ads": "Daily", Meta: "Daily", LinkedIn: "Daily", TikTok: "Weekly", Social: "Weekly", "Hiring & news": "Weekly" }, email: true, slack: false, home: true, dismissed: [] };
export const watchSettings = (s: State): WatchSettings => ({ ...WATCH_DEFAULTS, ...s.watch });

/** The most competitors a workspace watches. */
export const COMPETITOR_LIMIT = 50;
/** Past this many, adding one needs its new monthly cost agreed (`addCompetitor`'s second argument). */
export const COMPETITOR_ASK = 10;
export const COMPETITOR_ASK_LINE = `You watch ${COMPETITOR_ASK} already. Add it from Competitors: the new monthly cost shows there first`;
/** Reading a new competitor, in the demo: traffic, keywords, backlinks, AI answers, a few seconds each. */
export const READ_STEPS = ["Traffic", "Keywords", "Backlinks", "AI answers"] as const;
export const readingStep = (c: { reading?: { at: number; failed?: boolean } }) => (c.reading ? Math.min(READ_STEPS.length, Math.floor((now() - c.reading.at) / 3500)) : READ_STEPS.length);
