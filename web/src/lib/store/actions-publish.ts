// Actions, the pull request stage: what GitHub says about a page's pull request moves the page on. Merged →
// approved and the live check runs on its own (then Published); closed without merging → the page offers a new pull
// request or a download. lib/pr-watch.ts asks the server (app/api/search/publish/pr) and calls these.
import { jobKey } from "../search-live";
import type { Page, State } from "../types";
import { AFTER_MERGE_TRIES, mergedChecking } from "../page-review";
export { AFTER_MERGE_TRIES, mergedChecking };
import { now, store } from "./state";
import { notify, pageLog } from "./page-kit";
import { ensureJob } from "./live-jobs";

/** The live check, as "Check it's live" starts it (actions-page markLive), counted as one run after the merge. */
function checkAfterMerge(s: State, p: Page, url: string) {
  p.publish = { ...p.publish!, checking: url, checkError: undefined, afterMergeChecks: (p.publish?.afterMergeChecks ?? 0) + 1, afterMergeAt: now() };
  if (s.jobs?.[jobKey("check_live", p.id)]) delete s.jobs[jobKey("check_live", p.id)];
  ensureJob(s, "check_live", p.id, () => ({ url, site: s.context?.site ?? "", title: p.outline?.title ?? p.keyword, pageId: p.id }));
}

/** Checks run on their own after a merge (their site may take a few minutes to build), 3 minutes apart. */
const AFTER_MERGE_GAP = 180_000;

export const publishActions = {
  /** Live: GitHub's answer for a page waiting to merge. "open" and "unknown" change nothing. */
  prStatus(pageId: string, status: "open" | "merged" | "closed" | "unknown") {
    store.set((s) => {
      const p = s.pages.find((x) => x.id === pageId);
      if (!p || p.state !== "pr" || p.publish?.kind !== "github") return;
      const n = p.publish.prNumber ? ` #${p.publish.prNumber}` : "";
      if (status === "merged") {
        p.state = "approved";
        p.publish = { ...p.publish, merged: now(), prClosed: undefined, checkError: undefined, afterMergeChecks: 0 };
        pageLog(p, `Pull request${n} merged`);
        notify(s, `“${p.keyword}” was merged. Checking it's live.`, `/content/${p.id}`);
        if (p.publish.liveGuess) checkAfterMerge(s, p, p.publish.liveGuess);
      } else if (status === "closed") {
        p.state = "approved";
        p.publish = { ...p.publish, prClosed: true, checkError: undefined };
        pageLog(p, `Pull request${n} was closed without merging`);
      }
    });
  },
  /** Live: after a merge, check again while the page isn't live yet (up to AFTER_MERGE_TRIES runs). */
  recheckAfterMerge(pageId: string) {
    store.set((s) => {
      const p = s.pages.find((x) => x.id === pageId);
      const pub = p?.publish;
      if (!p || p.state !== "approved" || !pub?.merged || pub.checking || !pub.checkError || !pub.liveGuess) return;
      if ((pub.afterMergeChecks ?? 0) >= AFTER_MERGE_TRIES || now() - (pub.afterMergeAt ?? 0) < AFTER_MERGE_GAP) return;
      checkAfterMerge(s, p, pub.liveGuess);
    });
  },
};

/** Merged, and we're still checking it on our own: not on the person yet (the waiting-on-you list and counts skip it). */

/** Pages whose pull request we watch, and merged pages still waiting to show live. */
export const waitingToMerge = (s: State) => s.pages.filter((p) => p.state === "pr" && p.publish?.kind === "github" && !!p.publish.prUrl);
export const mergedNotLive = (s: State) => s.pages.filter((p) => p.state === "approved" && !!p.publish?.merged && !!p.publish.checkError && !p.publish.checking && (p.publish.afterMergeChecks ?? 0) < AFTER_MERGE_TRIES);
