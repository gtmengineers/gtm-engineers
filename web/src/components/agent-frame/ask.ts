"use client";
import { msg, t } from "@/lib/i18n";
// Where a person's typed ask goes when no flow or view matches it: a chief.ask answered on the server, where the agent
// can look things up and start work (asking first before anything that sends or spends). In the Mac app the AI there is
// the person's own Claude Code or Codex, through the app's AI bridge; elsewhere the company AI, with the picked Claude
// model or Auto's for the job. The answer comes back through chief.asks (live channel, no polling). An older Mac-app
// ask that was left waiting on this computer still carries on the next time the Mac app opens the chat.
import { askPrompt } from "@/lib/ask-prompt";
import { useEffect, useRef, useState } from "react";
import type { ChiefAsk, RunEvent } from "@/contracts/frame";
import type { ActionRes } from "@/contracts/shape";
import { everyVisible } from "@/lib/poll";
import { refreshView, runAction, useView } from "@/lib/data/hooks";

import { desktop, getChoice, jobKind } from "./ai-models";
import { chatOwner } from "./owner";
import { keepChat } from "./past-chats";
import { attachForAi, withFiles } from "./attach";
import type { Attached } from "@/components/agent-ui/kit";
const inFlight = new Set<string>();

/** A page being left cuts its requests off, and WebKit reports that as a failure before the page is gone: that isn't a
 *  failed send, so what's kept on this computer stays as it was for the next page to carry on. A page that stays after
 *  all (a leave that was cancelled, a download) gets its failure a few seconds later. */
let leaving = false;
if (typeof window !== "undefined") {
  const f = () => { leaving = true; window.setTimeout(() => { leaving = false; }, 3000); };
  window.addEventListener("beforeunload", f); window.addEventListener("pagehide", f);
}
const ifStaying = async () => { if (leaving) await new Promise((ok) => window.setTimeout(ok, 3000)); };

async function viaDesktop(): Promise<boolean> {
  const d = desktop(); if (!d || d.asksOnServer) return false;
  try {
    if (d.ai) return (await d.ai.list()).some((a) => a.installed && a.signedIn && a.models.length);
    const s = await d.claude.status(); return s.installed && s.signedIn;   // a Mac app from before 13 Dec
  } catch { return false; }
}
export type Turn = { role: "user" | "assistant"; text: string };
function runOnDesktop(a: { id: string; agent: string; ask: string }, context?: string) {
  const d = desktop(); if (!d || inFlight.has(a.id)) return;
  inFlight.add(a.id);
  // `context`: the agent's open cards (and Chief's morning brief), so it can say "Before that: 2 hot replies are waiting".
  const p = askPrompt(a.agent, a.ask, context);
  (d.ai ? d.ai.ask(p, { choice: getChoice(), kind: jobKind(a.ask) }) : d.claude.ask(p).then((text) => ({ text, by: "Claude Code", note: "" })))
    .then((o) => runAction("chief.askDone", { id: a.id, text: o.note ? `${o.text}\n\n(${o.note})` : o.text, by: o.by }))
    .catch((e: Error) => runAction("chief.askDone", { id: a.id, error: e.message }))
    .finally(() => inFlight.delete(a.id));
}

/** A new chat's id: the server keeps each chat's whole conversation under it. */
export const newChatId = () => `c-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
/** One chat per agent per page load, for chats that don't keep their own id. */
const pageChats = new Map<string, string>();
const pageChat = (agent: string) => { let id = pageChats.get(agent); if (!id) { id = newChatId(); pageChats.set(agent, id); } return id; };
/** What was said on screen, as plain turns for the AI (cards and Thinking lines left out). */
export function turnsOf(msgs: readonly object[]): Turn[] {
  const out: Turn[] = [];
  for (const m of msgs as { you?: string; say?: string | string[] }[]) {
    if (typeof m.you === "string") { if (m.you.trim()) out.push({ role: "user", text: m.you.trim() }); continue; }
    const say = Array.isArray(m.say) ? m.say.join("\n") : m.say;
    if (say?.trim()) out.push({ role: "assistant", text: say.trim() });
  }
  return out;
}

/** One id per send: sending it again (Retry, a lost reply) gets the first send's answer instead of a second run. */
export const newSendKey = () => `s-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;

/** Send an ask to the AI. Null: there's no AI here (the demo), keep the chat's own answer. `clientKey`: keep it to
 *  retry the same send safely. */
/** The server's "one answer at a time in a chat" refusal (crates/areas/src/b/jobs.rs BUSY_CHAT). */
const BUSY = /^Still answering your last message/;
/** About ten minutes of waiting for the answer before it, then it says so. */
const QUEUE_TRIES = 300;

export async function askAi(agent: string, ask: string, history: Turn[] = [], chatId: string = pageChat(agent), clientKey: string = newSendKey(), opts: { continueFrom?: string; /** Not kept in the outbox (a screen that keeps its own copy of the send, like Search's thread). */ unkept?: boolean } = {}): Promise<string | null> {
  // Kept on this computer before it goes: a reload or restart while it waits its turn (or
  // while the answer before it is still going) sends it again with the same send id, so it runs once, and the chat
  // shows it meanwhile.
  const kept = !opts.unkept && !!chatOwner();
  if (kept) putPending({ key: clientKey, owner: chatOwner(), agent, chatId, text: ask, continueFrom: opts.continueFrom, state: "sending", at: Date.now() });
  running.add(clientKey); emit();
  try {
    const via: "desktop" | "server" = (await viaDesktop()) ? "desktop" : "server";
    const choice = getChoice();
    // The whole conversation on screen goes with every question; the server keeps the chat and fits it to the prompt.
    const body = { agent, ask, via, chatId, history, clientKey, ...(opts.continueFrom ? { continueFrom: opts.continueFrom } : {}), ...(via === "server" && choice.startsWith("company:") ? { model: choice.slice(8) } : {}) };
    // A second message while the last one is still being answered waits its turn and goes right after (it was refused with "Not sent · Still answering your last message"). The same send id each try, so it runs once.
    let r: ActionRes<"chief.ask"> | undefined;
    for (let wait = 0; ; wait++) {
      try { r = await runAction("chief.ask", body); break; } catch (e) {
        if (!BUSY.test(e instanceof Error ? e.message : "") || wait >= QUEUE_TRIES) throw e;
        await new Promise((ok) => window.setTimeout(ok, 2000)); // ui-timer: the next try while the answer before it finishes
      }
    }
    // Answered on the server (on the Mac through this Mac's own AI): nothing to run here then.
    if (r.id && (r.via ?? via) === "desktop") runOnDesktop({ id: r.id, agent, ask }, r.context);
    if (kept) { if (r.id) patchPending(clientKey, { state: "sent", job: r.id }); else dropPending(clientKey); }
    return r.id;
  } catch (e) {
    await ifStaying();
    if (kept) patchPending(clientKey, { state: "failed", reason: e instanceof Error ? e.message : "" });
    throw e;
  } finally { running.delete(clientKey); emit(); }
}

/* ---------------------------------------------------------------------------------------------------- the outbox */

/** A send kept on this computer until the server has it. `sent`: the server took it (its
 *  job); kept until the chat's saved messages have that job, so nothing flickers away in between. */
export type Pending = { key: string; owner: string; agent: string; chatId: string; text: string; continueFrom?: string; /** `uploading`: its files are on their way, so it isn't a question yet. */ state: "uploading" | "sending" | "sent" | "failed"; job?: string; reason?: string; at: number };
const OUTBOX = "gtm-outbox";
const OUTBOX_EVENT = "gtm-outbox";
/** Sends going in this page (their promise is alive here). */
const running = new Set<string>();
/** Sends a screen shows itself (its own placeholder): the outbox's copy isn't drawn again. */
const claimed = new Map<string, number>();
const emit = () => { if (typeof window !== "undefined") window.dispatchEvent(new Event(OUTBOX_EVENT)); };
function readBox(): Pending[] {
  try {
    const all = JSON.parse(window.localStorage.getItem(OUTBOX) ?? "[]") as Pending[];
    // A send the server took an hour ago, or one left for a week, is done with.
    const now = Date.now();
    return Array.isArray(all) ? all.filter((p) => p && p.key && now - p.at < (p.state === "sent" ? 3_600_000 : 7 * 86_400_000)) : [];
  } catch { return []; }
}
function writeBox(list: Pending[]) { try { window.localStorage.setItem(OUTBOX, JSON.stringify(list.slice(-200))); } catch { /* private window: this tab only */ } emit(); }
function putPending(p: Pending) { writeBox([...readBox().filter((x) => x.key !== p.key), p]); }
function patchPending(key: string, patch: Partial<Pending>) { const list = readBox(); const i = list.findIndex((x) => x.key === key); if (i < 0) return; list[i] = { ...list[i]!, ...patch }; writeBox(list); }
/** A send given up (Discard), or one the chat now has. */
export function dropPending(key: string) { const list = readBox(); if (list.some((x) => x.key === key)) writeBox(list.filter((x) => x.key !== key)); }
/** Send a kept send again (Retry, or a reload while it waited): the same send id, so a send that did get through
 *  gets its first answer instead of a second run. */
export function resendPending(p: Pending) {
  if (running.has(p.key)) return;
  void askAi(p.agent, p.text, [], p.chatId, p.key, { continueFrom: p.continueFrom }).catch(() => {});
}
/** This screen shows the send `key` itself (its own placeholder); `false`: it doesn't any more. */
export function claimSend(key: string, on: boolean) {
  const n = (claimed.get(key) ?? 0) + (on ? 1 : -1);
  if (n > 0) claimed.set(key, n); else claimed.delete(key);
  emit();
}

/** A screen's claims on the sends it shows itself, for one chat (`ident`): another chat opened, or the screen gone,
 *  lets them go, so the chat they belong to draws them from the outbox. */
export function useSendClaims(ident: string): (key: string) => void {
  const mine = useRef(new Set<string>());
  useEffect(() => () => { for (const k of mine.current) claimSend(k, false); mine.current = new Set(); }, [ident]);
  return (k: string) => { if (!mine.current.has(k)) { mine.current.add(k); claimSend(k, true); } };
}

/** The kept sends of one chat that no screen shows itself (after a reload or restart, or the screen that sent it was
 *  left): the chat draws them, each as the question with its answer (Thinking until the server has it), or Not sent
 *  with Retry and Discard. One still waiting when the page loaded is sent again, once. One whose job the chat's saved
 *  messages now have goes (`savedJobs`). */
export function useOutbox(agent: string, chatId: string, on: boolean, savedJobs?: Set<string>): Pending[] {
  const [, tick] = useState(0);
  useEffect(() => {
    const f = () => tick((n) => n + 1);
    const g = (e: StorageEvent) => { if (e.key === OUTBOX) f(); };
    window.addEventListener(OUTBOX_EVENT, f); window.addEventListener("storage", g);
    return () => { window.removeEventListener(OUTBOX_EVENT, f); window.removeEventListener("storage", g); };
  }, []);
  const owner = chatOwner();
  const mine = on && owner && typeof window !== "undefined" ? readBox().filter((p) => p.owner === owner && p.agent === agent && p.chatId === chatId) : [];
  const done = mine.filter((p) => p.job && savedJobs?.has(p.job)).map((p) => p.key).join(",");
  const waiting = mine.filter((p) => p.state === "sending" && !running.has(p.key)).map((p) => p.key).join(",");
  useEffect(() => { for (const k of done ? done.split(",") : []) dropPending(k); }, [done]);
  useEffect(() => {
    if (!waiting) return;
    for (const p of readBox()) if (waiting.split(",").includes(p.key)) resendPending(p);
  }, [waiting]);
  // An upload the page was reloaded under is gone (the file too): Not sent, with its words.
  return mine.filter((p) => !claimed.has(p.key) && !(p.job && savedJobs?.has(p.job)))
    .map((p) => (p.state === "uploading" && !running.has(p.key) && p.at < performance.timeOrigin ? { ...p, state: "failed" as const, reason: t("The file didn't upload. Attach it again.") } : p));
}

/** This person's asks by id, for the chat to show their answers; in the Mac app, paused asks carry on. With a chat:
 *  every recent ask of that chat (an answer never drops off because another chat is busy). */
export function useAsks(chatId?: string): Map<string, ChiefAsk> {
  const rows = useView("chief.asks", chatId ? { chatId } : undefined).data?.rows ?? [];
  const d = desktop();
  useEffect(() => { if (d) for (const a of rows) if (a.state === "desktop") void viaDesktop().then((ok) => { if (ok) runOnDesktop(a); }); }, [rows, d]);
  return new Map(rows.map((a) => [a.id, a]));
}

/** The words an ask shows in the chat: "Thinking…" until it has an answer, then the answer and which model gave it. */
export const pendingLine = (a: ChiefAsk | undefined): string =>
  !a || a.state === "thinking" ? msg("Thinking…") : a.state === "desktop" ? (inFlight.has(a.id) ? msg("Thinking…") : desktop() ? msg("Carrying on on this computer…") : msg("Paused: open the Mac app to finish")) : a.text ?? "";

/** Stop a running answer: the server stops the AI (its whole process) and keeps what it had written. */
export const stopAsk = (id: string) => runAction("chief.stopAsk", { id });

/** A running answer as it goes (chief.runEvents, read four times a second while it runs, only while the tab is visible): the
 *  text so far, the step it's on, a retry's wait, and when it last said anything. A reload or a second window reads
 *  it again from the start. */
/** Words said before a tool ("I'm checking…") are a note beside the steps, never the answer; a long passage is. */
export const isNote = (s: string) => s.trim().length <= 280 && !/\n/.test(s.trim());
export type Live = { text: string; note?: string; step?: string; /** Every tool step so far, in order (one line each above the answer). */ steps: string[]; retryIn?: number; by?: string; quietFor: number };
export function useLive(id: string | undefined, running: boolean): Live {
  const [live, setLive] = useState<Live>({ text: "", steps: [], quietFor: 0 });
  const seen = useRef({ id: "", seq: 0, text: "", kept: 0, note: undefined as string | undefined, step: undefined as string | undefined, steps: [] as string[], retryIn: undefined as number | undefined, by: undefined as string | undefined, lastAt: Date.now() });
  useEffect(() => {
    if (!id || !running) return;
    if (seen.current.id !== id) seen.current = { id, seq: 0, text: "", kept: 0, note: undefined, step: undefined, steps: [], retryIn: undefined, by: undefined, lastAt: Date.now() };
    let busy = false, told = 0;
    const read = () => {
      if (busy) return; busy = true;
      runAction("chief.runEvents", { id, after: seen.current.seq }).then((r) => {
        const s = seen.current; if (s.id !== id) return;
        // It ended, and this screen still shows it going: the "changed" signal didn't reach it (Stop pressed, the
        // server done at once, the chat on "Thinking" for good). Read the answer again, once a second until it shows.
        if ((r.state === "done" || r.state === "failed") && Date.now() - told > 1000) { told = Date.now(); refreshView("chief.asks"); }
        for (const e of (r.events ?? []) as RunEvent[]) {
          s.seq = Math.max(s.seq, e.seq); s.lastAt = Date.now();
          if (e.kind === "text" && e.data.t) { s.text += e.data.t; s.retryIn = undefined; }
          else if (e.kind === "tool") { if (e.data.state === "start") { const tail = s.text.slice(s.kept); if (tail.trim()) { if (isNote(tail)) { s.note = tail.trim(); s.text = s.text.slice(0, s.kept); } else s.kept = s.text.length; } } s.step = e.data.state === "start" ? e.data.name : undefined; if (e.data.state === "start" && e.data.name && s.steps.at(-1) !== e.data.name) s.steps = [...s.steps, e.data.name]; }
          else if (e.kind === "retry") s.retryIn = e.data.in_s;
          else if (e.kind === "status" && e.data.by) s.by = e.data.by;
        }
        // The words after a tool start with the blank lines that set them apart from what was said before it; the finished
        // answer has none, and a different first letter would start the whole answer again.
        setLive({ text: s.text.trimStart(), note: s.note, step: s.step, steps: s.steps, retryIn: s.retryIn, by: s.by, quietFor: Math.round((Date.now() - s.lastAt) / 1000) });
      }).catch(() => {}).finally(() => { busy = false; });
    };
    read();
    // Four times a second while it runs (the server flushes every 150 ms): first words show within a quarter second of
    // arriving, not on the next whole second (answers arrived at 2, 3, 4 s).
    return everyVisible(read, 250 /* ui-timer: a running answer's events */);
  }, [id, running]);
  return seen.current.id === (id ?? seen.current.id) ? live : NOTHING;
}
const NOTHING: Live = { text: "", steps: [], quietFor: 0 };

/** Files attached to a question, sent once they're in, to the chat they were attached in.
 *  `stillHere`: that chat is still the one on screen, so `here` sends it the screen's usual way; otherwise it goes to
 *  its own chat from here (kept in the outbox, so that chat shows it), and a failed upload is kept there as Not sent.
 *  The words are in the outbox from the start (`claim`: this screen shows them itself), so leaving shows the upload in
 *  its own chat and a reload under it keeps the words. */
export function sendFilesTo(o: { claim: (key: string) => void; agent: string; chatId: string; text: string; att: Attached[]; stillHere: () => boolean; here: (full: string) => void; failedHere: (e: Error) => void }) {
  const key = newSendKey(), owner = chatOwner();
  const text = [o.text.trim(), ...o.att.map((a) => t("Attached {name}", { name: a.name }))].filter(Boolean).join("\n");
  o.claim(key);
  running.add(key);
  keepChat(o.agent, o.chatId); // before it goes: this chat reopens after a reload, with these words
  if (owner) putPending({ key, owner, agent: o.agent, chatId: o.chatId, text, state: "uploading", at: Date.now() });
  void attachForAi(o.att).then(
    (lines) => {
      running.delete(key);
      const full = withFiles(o.text, lines);
      if (o.stillHere()) { dropPending(key); o.here(full); return; }
      void askAi(o.agent, full, [], o.chatId, key).catch(() => {});
    },
    async (e: Error) => {
      await ifStaying();
      running.delete(key);
      if (o.stillHere()) { dropPending(key); o.failedHere(e); return; }
      patchPending(key, { state: "failed", reason: e?.message || t("The file didn't upload. Attach it again.") });
    },
  );
}

/** An opening with the chat's saved messages under it. The server keeps the opening as a new chat's first line: said
 *  once, not twice. */
export function openingThenSaved<T extends object>(opening: T[], saved: T[]): T[] {
  const words = (m?: T) => (m && "say" in m && typeof m.say === "string" ? m.say : "");
  return [...opening, ...(words(opening[0]) && words(opening[0]) === words(saved[0]) ? saved.slice(1) : saved)];
}
