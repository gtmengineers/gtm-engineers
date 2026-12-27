// Stopped server work: one record per stop, said once in the chat, kept in Work with its next step
// until the job runs again or it's dismissed. Pure, so lib/store/stops.check cases run on their own.
import type { State, Stop } from "../types";
import { uid } from "../uid";
import { keywordTitle } from "../keyword-title";

/** The reason without the old screen's pointer ("· Add money in Settings › Plan & usage"): the button is right there. */
export const stopReason = (t: string) => t.replace(/\s*·\s*(Add money in Settings › Plan & usage|Ask your GTM Engineers [a-z]+)$/, "").replace(/([^.!?])$/, "$1.");

/** What to do next, from the error's own words: money, your AI, Search Console, or try again. */
export function stopNext(error: string): Stop["next"] {
  if (/wallet|credit|not enough|add money|402|balance|spend limit/i.test(error)) return "money";
  if (/your ai|claude|chatgpt|api key|signed out|hasn't answered|didn't answer/i.test(error) && /connect|sign|reconnect|key/i.test(error)) return "ai";
  if (/search console/i.test(error) && /connect/i.test(error)) return "gsc";
  return "retry";
}

/** The thing that stopped, in a marketer's words. */
export function stopWhat(s: State, st: Pick<Stop, "kind" | "ref">): string {
  const p = s.pages.find((x) => x.id === st.ref);
  const name = p ? `“${p.outline?.title ?? p.planTitle ?? keywordTitle(p.keyword)}”` : "";
  switch (st.kind) {
    case "plan": return "The keyword plan";
    case "research": return p?.imported ? `The check against the top 10 for ${name}` : `The brief for ${name}`;
    case "outline": return `The outline for ${name}`;
    case "draft": return `The draft of ${name}`;
    case "revise": return `The changes to ${name}`;
    case "page_check": return "The page check";
    case "audit": return "The content audit";
    case "check_live": return `The live check for ${name}`;
    case "outreach": return `The pitch to ${st.ref}`;
    case "competitors": return "Reading your competitors";
    default: return "That job";
  }
}

/** "Stopped: the brief for “…”", for Work and the chat's card. */
export const stopTitle = (s: State, st: Pick<Stop, "kind" | "ref">) => { const w = stopWhat(s, st); return `Stopped: ${w.charAt(0).toLowerCase()}${w.slice(1)}`; };

/** Record a stop; an older open stop for the same job is replaced (one line per job, not one per try). */
export function addStop(s: State, kind: string, ref: string, text: string): Stop {
  const st: Stop = { id: uid(), at: Date.now(), kind, ref, text, next: stopNext(text) };
  s.stops = [...(s.stops ?? []).filter((x) => !(x.kind === kind && x.ref === ref)), st].slice(-20);
  return st;
}

/** The job is running again (or done): its stop leaves Work. */
export function clearStops(s: State, kind: string | ((k: string) => boolean), ref?: string) {
  const hit = (x: Stop) => (typeof kind === "string" ? x.kind === kind : kind(x.kind)) && (ref === undefined || x.ref === ref);
  if (s.stops?.some((x) => hit(x) && !x.done)) s.stops = s.stops.map((x) => (hit(x) ? { ...x, done: true } : x));
}

/** Open stops, newest first. */
export const openStops = (s: State) => (s.stops ?? []).filter((x) => !x.done).sort((a, b) => b.at - a.at);
