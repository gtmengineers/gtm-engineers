// The first run's progress, kept on the server (set-up part chief.firstRun) as it goes: a reload, a restart or the
// other window carries on where it was (the conversation, the site read in progress by its id, the corrections, the
// goal, the CRM) instead of starting over. Cleared by chief.welcome done/skipped, which ends the
// first run anyway.
import { useEffect, useRef } from "react";
import { runAction, useView } from "@/components/agent-ui/kit";
import type { SiteFacts } from "@/contracts/frame";

export type FirstRunItem = { kind: "chief"; text: string } | { kind: "you"; text: string } | { kind: "read"; domain: string; lines: string[] };
export type FirstRunSession = {
  step: string; items: FirstRunItem[]; url: string; readId: string; facts: SiteFacts | null; edited: string[];
  crm: string; goal: { kind: string; text: string } | null; pitched: boolean; at?: string;
};
/** Steps worth coming back to (before them there's nothing to lose; after them the first run is over). */
export const RESUMABLE = ["site", "reading", "read-failed", "pitch", "card", "goal", "goal-text", "crm", "crm-wait"];

/** The saved session (undefined while loading; null when there's none to resume). */
export function useSavedFirstRun(): FirstRunSession | null | undefined {
  const v = useView("frame.setup", { agent: "chief", part: "firstRun" });
  if (!v.data && !v.error) return undefined;
  const s = (v.data?.summary as { value?: FirstRunSession | null } | undefined)?.value;
  return s && RESUMABLE.includes(s.step) && Array.isArray(s.items) ? s : null;
}

/** Save the session a moment after it changes (only at steps worth coming back to). */
export function useKeepFirstRun(s: FirstRunSession) {
  const raw = JSON.stringify(s);
  const last = useRef("");
  useEffect(() => {
    if (!RESUMABLE.includes(s.step) || raw === last.current) return;
    const timer = setTimeout(() => {
      last.current = raw;
      void runAction("frame.saveSetup", { agent: "chief", part: "firstRun", value: { ...s, items: s.items.slice(-60), at: new Date().toISOString() } }).catch(() => { last.current = ""; });
    }, 500);
    return () => clearTimeout(timer);
  }, [raw]);   // eslint-disable-line react-hooks/exhaustive-deps
}
