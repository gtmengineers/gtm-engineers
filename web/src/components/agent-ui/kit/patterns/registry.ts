
import { msg, t } from "@/lib/i18n";
// The shared patterns' registries: every agent registers its
// saved things (Library), its data tools (Flows › Tools) and its typed phrases (the intent router) here, once, at
// module load. The kit's views read them; no agent builds its own Library, tool browser or "I can't" reply.
import type { ActionName, ListId, Params } from "@/contracts/shape";
import type { ReactNode } from "react";
import type { TableSpec } from "../table/types";

/* ------------------------------------------------------------------ 1 · Library */

/** The Library's tabs, in order; anything else goes under More. */
export const LIBRARY_KINDS = [msg("Drafts"), msg("Lists"), msg("Accounts"), msg("People"), msg("Keywords"), msg("Competitors"), msg("AI prompts"), msg("Pages"), msg("Creatives"), msg("Schedules & triggers")] as const;
export type LibraryKind = (typeof LIBRARY_KINDS)[number] | (string & {});
export type LibraryItem = {
  id: string;
  kind: LibraryKind;
  name: string;
  /** The agent that made it, by name ("Outbound"). */
  by: string;
  /** Not shown: the Library index endpoint (frame.library) holds every item's count. */
  rows?: number;
  updated: string;
  /** The rows, from a table endpoint (`useList`; its contract is a TablePage). */
  list?: ListId;
  params?: Params;
  /** UI extras on top of the endpoint's table (views, record pages, bulk actions). */
  decorate?: (spec: TableSpec) => TableSpec;
  /** Legacy: the rows built in the screen. Being moved to `list` (check:contracts flags it). */
  table?: () => TableSpec;
  /** How the rows show: "cards" for things you read whole (posts, issues, creatives without a picture file). */
  display?: "cards";
  /** Or: its own screen, for things a table can't show (pictures: a grid, not rows of text). */
  view?: () => import("react").ReactNode;
  /** Or: an artifact to open instead of a table (a competitor's page: "thing:ironclad"). */
  open?: string;
};
const library = new Map<string, LibraryItem>();
export function addLibraryItems(items: LibraryItem[]) { for (const i of items) library.set(i.id, i); }
export const libraryItems = (kind?: LibraryKind) => [...library.values()].filter((i) => !kind || i.kind === kind);
export const libraryItem = (id: string) => library.get(id);
export const libraryKinds = () => { const extra = [...new Set([...library.values()].map((i) => i.kind))].filter((k) => !(LIBRARY_KINDS as readonly string[]).includes(k)); return [...LIBRARY_KINDS, ...extra]; };

/* ------------------------------------------------------------------ 6 · Tools */

export type ToolInput = { id: string; label: string; placeholder?: string; options?: string[]; initial?: string };
export type ToolDef = {
  id: string;
  /** The agent that owns it ("search"), shown on the box with its face. */
  agent: string;
  name: string;
  /** One line: what comes back. */
  line: string;
  /** Said once, inside Run ("$0.02 a keyword"). */
  price?: string;
  /** For a real company, Run opens this panel of the agent instead (the real tool, e.g. "tool:keywords"). */
  panel?: string;
  /** A real company's price when its panel's differs from the demo's ("Free" when it costs nothing). */
  livePrice?: string;
  inputs: ToolInput[];
  /** The action that runs it (its contract: Action<inputs, TablePage>); the result is the shared table. */
  action?: ActionName;
  /** Legacy: the result built in the screen. Being moved to `action` (check:contracts flags it). */
  run?: (inputs: Record<string, string>) => TableSpec;
};
const tools = new Map<string, ToolDef>();
export function addTools(list: ToolDef[]) { for (const t of list) tools.set(t.id, t); }
export const allTools = (agent?: string) => [...tools.values()].filter((t) => !agent || t.agent === agent);
export const toolById = (id: string) => tools.get(id);

/* ------------------------------------------------------------------ 8 · Typed asks */

/** One thing a typed ask can land on: a flow, a tool, a saved thing, a panel. `go` does it (open, run, start). */
export type Intent = { id: string; label: string; agent?: string; phrases: string[]; go: () => void; sub?: string;
  /** How to do it by hand, in 1–3 plain steps (the Help chat answers with these, then "Take me there"). */
  howTo?: string[];
  /** Starts it for you (a flow): the Help chat shows "Do it for me". */
  doIt?: () => void };
const intents = new Map<string, Intent>();
export function addIntents(list: Intent[]) { for (const i of list) { if (!i.howTo?.length) GENERATED.add(i.id); else GENERATED.delete(i.id); intents.set(i.id, { ...i, howTo: i.howTo?.length ? i.howTo : howToFor(i) }); } }
/** Steps for an intent registered without its own: said from where it lives (a tool, a Library tab, a flow). */
function howToFor(i: Intent): string[] {
  const sub = i.sub ?? "";
  if (/tool/i.test(sub)) return [t("Open Flows (the store button) › Tools."), t("Pick “{value1}”, fill in what it asks, then Run; the result is a table.", { value1: i.label })];
  if (/^library/i.test(sub)) return [t("Press Library in the sidebar, then {value1}.", { value1: sub.replace(/^Library ›\s*/i, "") || t("the right tab") }), t("Open “{value1}” to see it as a table.", { value1: i.label })];
  if (/flow/i.test(sub) || !sub) return [t("Press Flows (the store button) and pick “{value1}”, or type it in the chat.", { value1: i.label }), t("Anything that costs money shows its price and waits for your yes.")];
  return [t("Open {sub}.", { sub: sub }), t("Look for “{value1}”, or type it in the chat.", { value1: i.label })];
}
export const allIntents = () => [...intents.values()];

const words = (t: string) => t.toLowerCase().replace(/[^a-z0-9 ]+/g, " ").split(/\s+/).filter((w) => w.length > 1 && !STOP.has(w));
const STOP = new Set(["the", "a", "an", "my", "our", "me", "to", "for", "of", "and", "please", "can", "you", "could", "would", "i", "we", "it", "this", "that", "with", "on", "in", "do", "how", "what", "show"]);
/** How well a typed ask matches an intent: whole-phrase hits first, then shared words (with simple stems). */
function score(ask: string, i: Intent): number {
  const t = ask.toLowerCase().trim();
  // Its own name beats someone else's phrase ("Weekly review" is Chief's flow, even if ABM lists it as a phrase).
  if (t === i.label.toLowerCase()) return 101;
  if (i.phrases.some((p) => t === p.toLowerCase())) return 100;
  // A phrase inside the ask: the longer (more specific) the phrase, the stronger the match.
  const inside = i.phrases.filter((p) => t.includes(p.toLowerCase())).map((p) => p.length);
  if (inside.length) return 60 + Math.min(30, Math.max(...inside));
  const a = words(t).map(stem);
  let best = 0;
  for (const p of [...i.phrases, i.label]) {
    const b = words(p).map(stem); if (!b.length) continue;
    const hit = b.filter((w) => a.some((x) => x === w || (x.length > 3 && w.startsWith(x)) || (w.length > 3 && x.startsWith(w)))).length;
    best = Math.max(best, (hit / b.length) * 50 + hit * 5);
  }
  return best;
}
const stem = (w: string) => w.replace(/(ings|ing|ers|er|es|s|ed)$/, "");

/** Where a typed ask goes: `hit` when one intent clearly matches, else the 3 closest for "Did you mean". Never empty
 *  while anything is registered, so no agent ever answers "I can't". */
export function routeAsk(ask: string, agent?: string): { hit?: Intent; closest: Intent[] } {
  const pool = allIntents().filter((i) => !agent || !i.agent || i.agent === agent || agent === "chief");
  const ranked = pool.map((i) => ({ i, s: score(ask, i) + (agent && i.agent === agent ? 3 : 0) })).sort((x, y) => y.s - x.s);
  const top = ranked[0];
  const second = ranked[1]?.s ?? 0;
  // A clear winner, or the only one whose own phrase is in the ask.
  // Two entries for the same thing (a flow and its help entry share a name) still count as one clear answer.
  const same = ranked[1] && ranked[1].s === top?.s && ranked[1].i.label.toLowerCase() === top?.i.label.toLowerCase();
  if (top && ((top.s >= 55 && second < top.s - 10) || (top.s >= 60 && (second < top.s || same)))) return { hit: top.i, closest: ranked.slice(1, 4).map((r) => r.i) };
  return { closest: ranked.slice(0, 3).map((r) => r.i) };
}

/* ------------------------------------------------------------------ 8 · Alerts */

/** "Tell me when…": what can happen (per agent), how soon, and where it arrives. */
export type AlertRule = { id: string; event: string; timing: string; where: ("app" | "email")[]; on: boolean };
export type AlertEvents = { events: string[]; timings?: string[] };
export const DEFAULT_TIMINGS = [msg("Right away"), msg("Within 5 min"), msg("Once an hour"), msg("In the morning summary")];

/** What the Notification Center shows from alerts (and anything else that notifies). */
export type Notice = { id: string; title: string; description: string; timestamp: string; group: string; category: "mentions" | "system" | "activity"; unread?: boolean; open?: string };
const notices: Notice[] = [];
const subs = new Set<() => void>();
export function notify(n: Notice) { notices.unshift(n); subs.forEach((f) => f()); }
export const allNotices = () => notices;
export const onNotices = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** A slot type for pattern-specific options (engines, country) under the Add-many box. */
export type Slot = ReactNode;

/* ------------------------------------------------------------------ 5 · Schedules */

/** Every schedule a screen lists, by id, so its row can open the editor in the right panel and the Library lists it. */
export type ScheduleEntry = { id: string; name: string; price?: string; value: { frequency: "every15" | "hourly" | "every4h" | "every6h" | "daily" | "weekdays" | "weekly" | "biweekly" | "monthly" | "custom"; weekday?: number; monthDay?: number; time: string; on: boolean; unit?: "day" | "week" | "month"; every?: number; weekdays?: number[]; monthDays?: number[]; nth?: { n: number; weekday: number }; times?: string[] }; agent?: string; readOnly?: boolean; note?: string; payFrom?: PayFrom; nextAt?: string; tz?: string };
/** Which budget a schedule's runs pay from (only when the company has named budgets). id null = the usual pick. */
export type PayFrom = { id: string | null; options: { id: string; name: string }[] };
const schedules = new Map<string, ScheduleEntry>();
export function addSchedules(list: ScheduleEntry[]) { for (const x of list) schedules.set(x.id, { ...schedules.get(x.id), ...x }); }
export const allSchedules = () => [...schedules.values()];
export const scheduleById = (id: string) => schedules.get(id);

/** Real how-to steps written by an agent for its intents (they win over generated ones). */
const howTos = new Map<string, string[]>();
export function addHowTo(map: Record<string, string[]>) { for (const [k, v] of Object.entries(map)) howTos.set(k, v); }
/** The frame tells the kit how to start a flow behind an intent (the same path as the Flows library's Run). */
type FlowHelp = { doIt?: () => void; steps?: string[] };
let flowHelp: ((i: Intent) => FlowHelp | undefined) | undefined;
export function setFlowHelp(f: (i: Intent) => FlowHelp | undefined) { flowHelp = f; }
/** The steps the Help chat shows: the agent's own words, else the flow's, else the generated ones. */
export const stepsOf = (i: Intent): string[] => howTos.get(i.id) ?? (i.howTo && !GENERATED.has(i.id) ? i.howTo : undefined) ?? flowHelp?.(i)?.steps ?? i.howTo ?? [];
/** "Do it for me": the intent's own, else its flow's start. */
export const doItOf = (i: Intent): (() => void) | undefined => i.doIt ?? flowHelp?.(i)?.doIt;
const GENERATED = new Set<string>();
