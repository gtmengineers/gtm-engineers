"use client";
// The agents speaking up in their own chats: what each one noticed in data already in (chief.inbox). A new message types
// itself out once; one already shown renders at once. Each has its evidence in a grey line, the account's sources as
// chips, who wrote the words, one button and four quiet answers (Not now, Already done, Not useful, Wrong) whose reply
// shows in place. Chief of staff also speaks the urgent ones and the account stories, and rolls up "while you were away".
// Desktop notifications go out once per message, at a break: never while the person is typing in the chat box.
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import { RiCheckLine } from "@remixicon/react";
import { AgentMsg, runAction, useFrame, useView, type AgentDef } from "@/components/agent-ui/kit";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { cx } from "@/components/agent-ui/utils/cx";
import { everyVisible } from "@/lib/poll";
import type { ActionName } from "@/contracts/shape";
import type { AgentKey, InboxAnswer, InboxAway, InboxRow, SuggestionOpen } from "@/contracts/frame";
import { t, tn, tx } from "@/lib/i18n";
import { agentOf } from "./registry";
import { Said, Typed } from "./typing";
import { hrefFor } from "./suggestions-panel";

const QUIET = "inline-flex h-7 shrink-0 cursor-pointer items-center rounded-lg px-2 text-[13px] font-medium text-text-tertiary outline-none hover:bg-background-secondary-hover hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring disabled:cursor-default disabled:opacity-50";
const asDef = (k: AgentKey): AgentDef => { const a = agentOf(k) ?? agentOf("chief")!; return { id: a.key, name: a.name, tint: a.tint, href: a.href, preview: "" }; };
const nameOf = (k: string) => agentOf(k)?.name ?? t("Chief of staff");

/* ------------------------------------------------------------------ shared state (one per window) */

type Answered = { row: InboxRow; said: string };
const state = { typed: new Set<string>(), spoken: new Set<string>(), answered: new Map<string, Answered>(), away: null as InboxAway | null, v: 0 };
const subs = new Set<() => void>();
const bump = () => { state.v += 1; for (const f of subs) f(); };
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
const useStore = () => useSyncExternalStore(subscribe, () => state.v, () => 0);

/** Ids an agent has already said in a chat (and the suggestion each points at), so the cards don't say them again. */
export function useSpokenIds(): Set<string> {
  useStore();
  const rows = inboxRows(useView("chief.inbox").data);
  const out = new Set(state.spoken);
  for (const r of rows) if (r.delivered) for (const id of idsOf(r)) out.add(id);
  return out;
}
const idsOf = (r: InboxRow) => { const a = r.button?.args?.id; return typeof a === "string" && r.button?.action.startsWith("chief.suggestion") ? [r.id, a] : [r.id]; };

let seenQueue: string[] = [];
let seenTimer: ReturnType<typeof setTimeout> | undefined;
function markSeen(r: InboxRow) {
  const fresh = !state.spoken.has(r.id);
  for (const id of idsOf(r)) state.spoken.add(id);
  if (fresh) bump();
  if (r.delivered || seenQueue.includes(r.id)) return;
  seenQueue.push(r.id);
  clearTimeout(seenTimer);
  seenTimer = setTimeout(() => { const ids = seenQueue; seenQueue = []; if (ids.length) void runAction("chief.inboxSeen", { ids }).catch(() => {}); }, 800); /* ui-timer: one call for a few messages */
}

/** Server answers either a Page (rows, summary.away) or { rows, away } at the top. */
function inboxRows(d: unknown): InboxRow[] {
  const x = d as { rows?: InboxRow[] } | undefined;
  return Array.isArray(x?.rows) ? x!.rows : [];
}
function inboxAway(d: unknown): InboxAway | null {
  const x = d as { summary?: { away?: InboxAway | null }; away?: InboxAway | null } | undefined;
  return x?.summary?.away ?? x?.away ?? null;
}

/* ------------------------------------------------------------------ breaks: never mid-typing */

let lastKey = 0;
const IDLE_MS = 6000;
const composing = () => {
  if (typeof document === "undefined") return false;
  const el = document.activeElement;
  return !!el?.closest?.("[data-composer]") && Date.now() - lastKey < IDLE_MS;
};
let breakTimer: ReturnType<typeof setTimeout> | undefined;
let breakListening = false;
function listenForBreaks() {
  if (breakListening || typeof document === "undefined") return;
  breakListening = true;
  document.addEventListener("keydown", (e) => {
    if (!(e.target as Element | null)?.closest?.("[data-composer]")) return;
    const was = Date.now() - lastKey < IDLE_MS;
    lastKey = Date.now();
    if (!was) bump();
    clearTimeout(breakTimer);
    breakTimer = setTimeout(bump, IDLE_MS + 50); /* ui-timer: the break after the person stops typing */
  }, true);
  document.addEventListener("focusout", (e) => { if ((e.target as Element | null)?.closest?.("[data-composer]")) setTimeout(bump, 0); /* ui-timer: after focus has moved */ }, true);
}
/** True when the person isn't typing in a chat box (a break). */
function useAtBreak() { useStore(); useEffect(listenForBreaks, []); return !composing(); }

/* ------------------------------------------------------------------ the watcher: polling and notifications */

const NOTIFIED_KEY = "gtm-inbox-notified";
const notifiedIds = (): string[] => { try { return JSON.parse(localStorage.getItem(NOTIFIED_KEY) ?? "[]") as string[]; } catch { return []; } };
const keepNotified = (ids: string[]) => { try { localStorage.setItem(NOTIFIED_KEY, JSON.stringify(ids.slice(-200))); } catch { /* storage off */ } };
type Notifier = { notify?: (title: string, body: string) => Promise<unknown> };
const NO_WATCH = /^\/agent\/(quick|sign-in|start|setup|states|mocks|dev-contracts|blobs|r)(\/|$)/;

/** Mounted once for the agent screens: asks for new messages every minute while visible and on focus, and sends the
 *  desktop notifications at the next break. */
export function InboxWatcher() {
  const path = usePathname() ?? "";
  return NO_WATCH.test(path) || !path.startsWith("/agent") ? null : <Watch />;
}
function Watch() {
  const q = useView("chief.inbox");
  const refetch = useRef(q.refetch); refetch.current = q.refetch;
  useEffect(() => {
    const stop = everyVisible(() => refetch.current(), 60_000);
    const focus = () => refetch.current();
    window.addEventListener("focus", focus);
    return () => { stop(); window.removeEventListener("focus", focus); };
  }, []);
  const atBreak = useAtBreak();
  const rows = inboxRows(q.data);
  const due = rows.filter((r) => r.notify).map((r) => r.id).join(",");
  useEffect(() => {
    if (!due || !atBreak) return;
    const done = notifiedIds();
    const send = rows.filter((r) => r.notify && !done.includes(r.id));
    if (!send.length) return;
    const d = (window as unknown as { gtmDesktop?: Notifier }).gtmDesktop;
    for (const r of send) {
      const title = nameOf(r.agent), body = tx(r.text);
      if (d?.notify) void d.notify(title, body).catch(() => {});
      else if (document.hidden && typeof Notification !== "undefined" && Notification.permission === "granted") new Notification(title, { body });
    }
    const ids = send.map((r) => r.id);
    keepNotified([...done, ...ids]);
    void runAction("chief.inboxSeen", { ids: [], notified: ids }).catch(() => {});
  }, [due, atBreak]);   // eslint-disable-line react-hooks/exhaustive-deps
  return null;
}

/* ------------------------------------------------------------------ in a chat */

const showsIn = (agent: AgentKey) => (r: InboxRow) => r.lane !== "digest" && (agent === "chief" ? r.agent === "chief" || r.lane === "now" || !!r.story : r.agent === agent);

/** For a chat: `history` (what was already there when the chat opened) goes after the opening messages; `arrivals`
 *  (what comes in while it's open), each with its id, for the chat to place where the thread was when it came. */
export function useAgentInbox(agent: AgentKey, onGrow?: () => void): { history: ReactNode; arrivals: Arrival[] } {
  useStore();
  const q = useView("chief.inbox");
  const atBreak = useAtBreak();
  const server = inboxRows(q.data);
  const away = agent === "chief" ? (inboxAway(q.data) ?? state.away) : null;
  if (away && state.away?.since !== away.since) state.away = away;
  const all = [...server, ...[...state.answered.values()].map((a) => a.row).filter((r) => !server.some((s) => s.id === r.id))]
    .filter(showsIn(agent)).filter((r) => !away?.ids.includes(r.id))
    .sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
  const first = useRef<Set<string> | null>(null);
  if (first.current === null && q.data) first.current = new Set(all.map((r) => r.id));
  const had = first.current ?? new Set<string>();
  const grow = useRef(onGrow); grow.current = onGrow;
  const awayTyping = !!away && !state.typed.has(`away:${away.since}`);
  const shown = (rows: InboxRow[], lead?: ReactNode) => {
    const out: Arrival[] = [];
    for (const r of lead && awayTyping ? [] : rows) {
      const instant = r.delivered || state.typed.has(r.id);
      if (!instant && !atBreak) break;   // wait for a break before speaking
      out.push({ id: r.id, node: <InboxMsg key={r.id} row={r} chat={agent} typed={!instant} onTick={() => grow.current?.()} /> });
      if (!instant) break;               // one at a time: the next waits until this one has finished typing
    }
    return out;
  };
  const list = (rows: InboxRow[], lead?: ReactNode) => {
    const out = [...(lead ? [lead] : []), ...shown(rows, lead).map((x) => x.node)];
    return out.length ? <>{out}</> : null;
  };
  const awayBlock = away ? <AwayMsg key="away" away={away} rows={server.filter((r) => away.ids.includes(r.id))} onTick={() => grow.current?.()} /> : null;
  return { history: list(all.filter((r) => had.has(r.id)), awayBlock), arrivals: shown(all.filter((r) => !had.has(r.id))) };
}

export type Arrival = { id: string; node: ReactNode };
/** Where a chat's arrivals go: each stays where the thread was when it came (`at(i)`: before item i; `late`: after the
 *  last), so turns sent after it show below it. `count` is how many items the thread has now. */
export function useArrivalSlots(arrivals: Arrival[]) {
  const anchors = useRef(new Map<string, number>());
  return (count: number, from = 0) => {
    for (const a of arrivals) if (!anchors.current.has(a.id)) anchors.current.set(a.id, count);
    const pos = (a: Arrival) => Math.max(from, anchors.current.get(a.id) ?? count);
    return { at: (i: number) => arrivals.filter((a) => pos(a) === i).map((a) => a.node), late: arrivals.filter((a) => pos(a) >= count).map((a) => a.node) };
  };
}

function InboxMsg({ row, chat, typed, onTick }: { row: InboxRow; chat: AgentKey; typed: boolean; onTick?: () => void }) {
  const [typing, setTyping] = useState(typed);
  useEffect(() => { if (!typing) markSeen(row); }, [typing, row]);
  const text = tx(row.text);
  return (
    <AgentMsg agent={asDef(row.agent)} named={row.agent !== chat} actions={false}>
      {typing ? <Typed text={text} onTick={onTick} onDone={() => { state.typed.add(row.id); setTyping(false); bump(); }} /> : <><Said text={text} /><Extras row={row} /></>}
    </AgentMsg>
  );
}

/** Why, the story's sources, who wrote it, the button and the four quiet answers. */
function Extras({ row }: { row: InboxRow }) {
  const kept = state.answered.get(row.id);
  const [said, setSaid] = useState(kept?.said ?? "");
  const [busy, setBusy] = useState<"" | "act" | InboxAnswer>("");
  const [err, setErr] = useState("");
  const router = useRouter();
  const { openArtifact } = useFrame();
  const open = (o: SuggestionOpen) => {
    const here = typeof window !== "undefined" ? window.location.pathname : "";
    const mine = o.agent === "chief" ? ["/agent", "/agent/chief"] : [`/agent/${o.agent}`];
    if (mine.includes(here) && o.panel && !Object.keys(o.params ?? {}).length) openArtifact(o.panel);
    else router.push(hrefFor(o));
  };
  const fail = (e: unknown) => setErr(e instanceof Error && e.message ? t("Didn't go through: {error}", { error: e.message }) : t("Didn't go through. Try again."));
  const act = async () => {
    if (!row.button) return;
    setBusy("act"); setErr("");
    try {
      const r = (await runAction(row.button.action as ActionName, (row.button.args ?? {}) as never)) as { open?: SuggestionOpen; said?: string } | undefined;
      const line = r?.said ?? t("Done");
      state.answered.set(row.id, { row, said: line }); setSaid(line); bump();
      if (r?.open) open(r.open);
    } catch (e) { fail(e); } finally { setBusy(""); }
  };
  const answer = async (a: InboxAnswer) => {
    setBusy(a); setErr("");
    try {
      const r = await runAction("chief.suggestionAnswer", { id: row.id, answer: a });
      const line = r?.said ?? t("Noted.");
      state.answered.set(row.id, { row, said: line }); setSaid(line); bump();
    } catch (e) { fail(e); } finally { setBusy(""); }
  };
  const ANSWERS: [InboxAnswer, string, string][] = [
    ["not_now", t("Not now"), t("Bring it back tomorrow")],
    ["done", t("Already done"), t("Close it and check the result in 14 days")],
    ["not_useful", t("Not useful"), t("Show fewer like this")],
    ["wrong", t("Wrong"), t("Stop this one and log why")],
  ];
  return (
    <div className="flex flex-col gap-1.5 ps-1">
      {row.why && <p className="text-[13px] leading-[18px] text-text-tertiary">{tx(row.why)}</p>}
      {(row.story?.sources.length || row.wordsBy) && (
        <div className="flex flex-wrap items-center gap-1.5">
          {row.story?.sources.map((s) => <span key={s} className="rounded-full bg-background-tertiary-default px-2 py-0.5 text-[12px] leading-4 text-text-secondary" title={tx(row.story!.account)}>{tx(s)}</span>)}
          {row.wordsBy && <span className="text-[12px] leading-4 text-text-tertiary">{row.wordsBy === "ChatGPT" ? t("Written with your ChatGPT plan") : t("Written with your Claude plan")}</span>}
        </div>
      )}
      {said ? (
        <p className="flex items-center gap-1.5 text-body-2-regular text-text-secondary" role="status"><RiCheckLine className="size-4 shrink-0 text-state-success-text" aria-hidden />{tx(said)}</p>
      ) : (
        <div className="flex flex-wrap items-center gap-1 pt-0.5">
          {row.button && <Button size="small" variant="secondary" busy={busy === "act"} onClick={() => void act()} className="me-1">{tx(row.button.label)}</Button>}
          {ANSWERS.map(([a, label, hint]) => (
            <button key={a} type="button" className={QUIET} data-hint={hint} aria-description={hint} disabled={!!busy} onClick={() => void answer(a)}>{label}</button>
          ))}
        </div>
      )}
      {err && <p className="text-body-2-regular text-state-error-text" role="alert">{err}</p>}
    </div>
  );
}

/** "While you were away": one message from Chief of staff, the items folded under it. */
function AwayMsg({ away, rows, onTick }: { away: InboxAway; rows: InboxRow[]; onTick?: () => void }) {
  const key = `away:${away.since}`;
  const [typing, setTyping] = useState(() => !state.typed.has(key));
  const [open, setOpen] = useState(false);
  const atBreak = useAtBreak();
  useEffect(() => { if (!typing) for (const r of rows) markSeen(r); }, [typing, rows]);
  if (typing && !atBreak) return null;
  const text = tx(away.text);
  return (
    <AgentMsg agent={asDef("chief")} actions={false}>
      {typing ? <Typed text={text} onTick={onTick} onDone={() => { state.typed.add(key); setTyping(false); bump(); }} /> : <>
        <Said text={text} />
        {rows.length > 0 && <div className="flex flex-col gap-3 ps-1">
          <button type="button" className={cx(QUIET, "w-fit px-1")} aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? t("Hide") : tn(rows.length, "Show {count} thing", "Show the {count} things")}
          </button>
          {open && rows.map((r) => (
            <div key={r.id} className="flex flex-col gap-1.5 border-s-2 border-separator-border ps-3">
              <p className="text-body-2-medium text-text-secondary">{nameOf(r.agent)}</p>
              <p className="text-[14px] leading-5 text-text-primary">{tx(r.text)}</p>
              <Extras row={r} />
            </div>
          ))}
        </div>}
      </>}
    </AgentMsg>
  );
}
