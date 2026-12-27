"use client";
// The pull request stage: live, we ask GitHub where each page's pull request is. The content page asks every
// minute for its own page; the app asks every 5 minutes for every page waiting to merge, so "Merge or close the pull
// request" leaves the waiting-on-you list once it's merged or closed. Merged pages that aren't live yet are checked again
// on their own (lib/store/actions-publish.ts). Timers run only while the tab is visible (lib/poll.ts).
import { useEffect } from "react";
import { isLive } from "./mode";
import { everyVisible } from "./poll";
import { act, helpers, useStore } from "./store";
import { mergedNotLive, waitingToMerge } from "./store/actions-publish";
import type { Page } from "./types";

async function ask(p: Page) {
  const url = p.publish?.prUrl;
  if (!url) return;
  const j = await fetch(`/api/search/publish/pr?url=${encodeURIComponent(url)}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
  const st = j?.status;
  if (st === "merged" || st === "closed" || st === "open" || st === "unknown") act.prStatus(p.id, st);
}

/** One page: every minute while it's open (and once right away). */
export function usePrWatch(p: Page) {
  const watch = isLive() && p.state === "pr" && p.publish?.kind === "github" && !!p.publish.prUrl;
  const after = isLive() && p.state === "approved" && !!p.publish?.merged;
  const url = p.publish?.prUrl;
  useEffect(() => {
    if (!watch && !after) return;
    const run = () => { const q = helpers.state().pages.find((x) => x.id === p.id) ?? p; if (q.state === "pr") void ask(q); else act.recheckAfterMerge(q.id); };
    run();
    return everyVisible(run, 60_000);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [watch, after, p.id, url]);
}

/** Every page waiting to merge, every 5 minutes (mounted once in the shell). */
export function usePrWatchAll() {
  const s = useStore();
  const n = isLive() ? waitingToMerge(s).length + mergedNotLive(s).length : 0;
  useEffect(() => {
    if (!n) return;
    const run = () => {
      lastAll = Date.now();
      const st = helpers.state();
      for (const p of waitingToMerge(st)) void ask(p);
      for (const p of mergedNotLive(st)) act.recheckAfterMerge(p.id);
    };
    // Once on opening the app (not again on every screen change), then every 5 minutes.
    if (Date.now() - lastAll > 300_000) run();
    return everyVisible(run, 300_000);
  }, [n]);
}
let lastAll = 0;
