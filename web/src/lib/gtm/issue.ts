// One newsletter issue's own plan and its send time. Several issues can be planned at once (from a chat, the
// API or here), so what goes in an issue is what its own plan says; the ideas list is only things to add to it.
import type { Gtm, Issue } from "./types";

/** What's planned in this issue, the lead first ([] = nothing yet). */
export const planItems = (i: Issue): string[] => [i.plan?.lead ?? "", ...(i.plan?.items ?? [])].filter((x) => x.trim());
/** What gets written: the issue's own items; an issue with none yet (planned here) takes the ticked ideas. */
export function planPicks(g: Gtm, i: Issue): string[] {
  const own = planItems(i);
  return own.length ? own : (g.newsletter.ideas ?? []).filter((x) => x.on).map((x) => x.text);
}
/** The day it goes out, "YYYY-MM-DD" ("" = not picked). A day asked for in a chat used to be saved as a full time. */
export const issueDay = (i: Pick<Issue, "sendAt">): string => String(i.sendAt ?? "").slice(0, 10);
/** The hour it goes out: its own when one was given, else its newsletter's. */
export const issueTime = (i: Issue, nl: Gtm["newsletter"]): string => i.sendTime || (i.nl ? nl.lists?.find((x) => x.id === i.nl)?.time : "") || nl.time || "09:00";
/** That day and hour in this browser's time zone, as the newsletter tools take it. */
export function sendTimeOf(i: Issue, nl: Gtm["newsletter"]): string {
  const d = new Date(`${issueDay(i)}T${issueTime(i, nl)}:00`);
  if (Number.isNaN(d.getTime())) throw new Error("Pick a send time");
  return d.toISOString();
}
