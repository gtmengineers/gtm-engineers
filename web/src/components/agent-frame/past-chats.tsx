"use client";
// Past chats with one agent: newest first, searched by title and words said, renamed, archived (and back),
// deleted for good. Opening one brings it back in the chat with its newest messages; "Load earlier" pages back.
// Which chat an agent's screen shows is kept on this computer, so a reload or restart opens the same chat.
import { useEffect, useRef, useState } from "react";
import type { PastChat } from "@/contracts/frame";
import { runAction, useView } from "@/lib/data/hooks";
import { adapter } from "@/lib/data";
import { chatOwner } from "./owner";
import { t, tx } from "@/lib/i18n";
import { plainText } from "@/lib/plain-text";
import { ConfirmButton } from "@/components/agent-ui/kit";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { newChatId } from "./ask";
import { Group, Line, LoadFailed, Primary, Row, Skeleton, Warn } from "./ui";

/** Who the kept chat belongs to: the company and the person signed in ("" before the session loads, or in the demo). A
 *  chat id kept for one company or person never opens for another on the same computer. */
export { chatOwner } from "./owner";
const KEY = (agent: string) => { const o = chatOwner(); return o ? `gtm-chat:${o}:${agent}` : `gtm-chat:${agent}`; };
/** The chat last open with this agent on this computer. */
export function lastChat(agent: string): string | null {
  try { return window.localStorage.getItem(KEY(agent)); } catch { return null; }
}
/** Remember the chat open with this agent (once it has a message), or forget it (a new chat). */
export function keepChat(agent: string, id: string | null) {
  try { if (id) window.localStorage.setItem(KEY(agent), id); else window.localStorage.removeItem(KEY(agent)); } catch { /* private mode: the chat still works, it just won't reopen */ }
}
/** A chat started before the session loaded was kept without an owner: once the company and person are known it's
 *  theirs, or a reload would open a new chat. Only the chat this screen started, never one left by someone else. */
export function claimChat(agent: string, id: string) {
  try {
    const early = `gtm-chat:${agent}`;
    if (!chatOwner() || window.localStorage.getItem(early) !== id) return;
    keepChat(agent, id); window.localStorage.removeItem(early);
  } catch { /* private mode */ }
}
/** Open a past chat in the agent's screen (app.tsx listens). */
export const OPEN_CHAT = "agent-frame:open-chat";
export function openChat(agent: string, id: string) {
  keepChat(agent, id);
  window.dispatchEvent(new CustomEvent(OPEN_CHAT, { detail: { agent, id } }));
}

/** Runs `fn` when a past chat of this agent is opened from Past chats (a screen in its New chat state leaves it, so the
 *  picked chat shows with its messages). */
export function useOnOpenChat(agent: string, fn: () => void) {
  const ref = useRef(fn); ref.current = fn;
  useEffect(() => {
    const on = (e: Event) => { if ((e as CustomEvent<{ agent: string }>).detail?.agent === agent) ref.current(); };
    window.addEventListener(OPEN_CHAT, on);
    return () => window.removeEventListener(OPEN_CHAT, on);
  }, [agent]);
}

/** The chat an agent's screen shows: the one last open with this agent for this company and
 *  person (leaving and coming back, a reload), a new one when `fresh` (New chat), or a past one opened from Past
 *  chats. `keep()` before a send: the chat then reopens even if the screen is left while the send is on its way. */
export function useKeptChat(agent: string, fresh = false) {
  const [chat, setChat] = useState(() => {
    if (fresh) { keepChat(agent, null); return { id: newChatId(), reopened: false }; }
    const id = typeof window !== "undefined" ? lastChat(agent) : null;
    return id ? { id, reopened: true } : { id: newChatId(), reopened: false };
  });
  // The session loads after the first frame: then the company and person's own kept chat.
  const owner = useView("frame.session").data ? chatOwner() : "";
  // Another company or person signed in: their own kept chat, or a new one; never the last
  // person's chat id, in New chat too.
  const was = useRef(owner);
  const shown = useRef(chat); shown.current = chat;
  useEffect(() => {
    if (owner && !was.current && !shown.current.reopened) claimChat(agent, shown.current.id);
    const switched = !!was.current && was.current !== owner; was.current = owner;
    if (fresh) { if (switched) setChat({ id: newChatId(), reopened: false }); return; }
    const id = lastChat(agent);
    setChat((c) => (id ? (c.id === id ? c : { id, reopened: true }) : switched ? { id: newChatId(), reopened: false } : c));
  }, [agent, owner, fresh]);
  useEffect(() => {
    const on = (e: Event) => { const d = (e as CustomEvent<{ agent: string; id: string }>).detail; if (d?.agent === agent) setChat({ id: d.id, reopened: true }); };
    window.addEventListener(OPEN_CHAT, on);
    return () => window.removeEventListener(OPEN_CHAT, on);
  }, [agent]);
  return { ...chat, keep: () => keepChat(agent, chat.id) };
}

const INPUT = "h-9 w-full min-w-0 rounded-lg bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const when = (iso: string) => new Date(iso).toLocaleDateString(undefined, { month: "short", day: "numeric" });

function ChatRow({ c, agent, current }: { c: PastChat; agent: string; current?: string }) {
  const [editing, setEditing] = useState(false);
  const [title, setTitle] = useState(c.title);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const act = async (f: () => Promise<unknown>) => {
    setBusy(true); setErr("");
    try { await f(); setEditing(false); } catch (e) { setErr(e instanceof Error ? e.message : t("That didn't work · try again")); }
    setBusy(false);
  };
  const rename = () => { if (title.trim()) void act(() => runAction("chief.renameChat", { chatId: c.id, title: title.trim() })); };
  if (editing) return (
    <Row label={<input aria-label={t("Chat name")} value={title} autoFocus onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") rename(); if (e.key === "Escape") setEditing(false); }} className={INPUT} />} sub={err ? tx(err) : undefined}>
      <span className="flex items-center gap-1">
        <Primary label={t("Save name")} busy={busy} disabled={busy || !title.trim()} onClick={rename} />
        <Primary label={t("Cancel")} variant="ghost" onClick={() => { setTitle(c.title); setEditing(false); }} />
      </span>
    </Row>
  );
  return (
    <Row label={plainText(c.title ?? "") || t("Untitled chat")} sub={err ? tx(err) : `${when(c.updatedAt)} · ${plainText(c.line)}`}>
      <span className="flex items-center gap-1">
        {/* The chat already open can be picked too: it catches up with the server. */}
        {!c.archived && <Primary label={c.id === current ? t("Open now") : t("Open")} variant="secondary" onClick={() => openChat(agent, c.id)} />}
        <Primary label={t("Rename")} variant="ghost" onClick={() => setEditing(true)} />
        <Primary label={c.archived ? t("Restore") : t("Archive")} variant="ghost" busy={busy} disabled={busy} onClick={() => void act(() => runAction("chief.archiveChat", { chatId: c.id, archived: !c.archived }))} />
        <ConfirmButton label={t("Delete")} question={t("Delete for good?")} yes={t("Delete")} onConfirm={() => void act(() => runAction("chief.deleteChat", { chatId: c.id }).then(() => { if (c.id === current) keepChat(agent, null); }))} />
      </span>
    </Row>
  );
}

export function PastChats({ agent }: { agent: string }) {
  const [q, setQ] = useState("");
  const [archived, setArchived] = useState(false);
  const params = { agent, q: q.trim() || undefined, archived: archived || undefined };
  const v = useView("chief.chats", params);
  // Every chat stays reachable (the list stopped at 100): later pages load on "Show more chats".
  const [more, setMore] = useState<{ ident: string; rows: PastChat[]; next: string | null; busy: boolean; failed: boolean }>({ ident: "", rows: [], next: null, busy: false, failed: false });
  const ident = JSON.stringify(params);
  const extra = more.ident === ident ? more : { ident, rows: [], next: null, busy: false, failed: false };
  const first = v.data?.rows;
  const next = extra.rows.length ? extra.next : (v.data?.nextCursor as string | null | undefined) ?? null;
  const seen = new Set(first?.map((c) => c.id));
  const rows = first ? [...first, ...extra.rows.filter((c) => !seen.has(c.id))] : undefined;
  const now = useRef(ident); now.current = ident;
  const loadMore = () => {
    if (!next) return;
    const asked = ident;
    setMore({ ...extra, busy: true, failed: false });
    adapter.view("chief.chats", { ...params, before: next }).then(
      (p) => { if (now.current === asked) setMore((m) => ({ ident: asked, rows: [...(m.ident === asked ? m.rows : []), ...(p.rows as PastChat[])], next: p.nextCursor ?? null, busy: false, failed: false })); },
      () => { if (now.current === asked) setMore((m) => ({ ...(m.ident === asked ? m : extra), busy: false, failed: true })); },
    );
  };
  const current = typeof window !== "undefined" ? lastChat(agent) ?? undefined : undefined;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Past chats")} sub={t("Every chat stays here until you delete it")} />
      <div className="flex items-center gap-2">
        <input aria-label={t("Search chats")} value={q} placeholder={t("Search chats")} onChange={(e) => setQ(e.target.value)} className={INPUT} />
        <Primary label={archived ? t("Show chats") : t("Show archived")} variant="ghost" onClick={() => setArchived((a) => !a)} />
      </div>
      {v.error && rows === undefined ? <LoadFailed what={t("chats")} onRetry={v.refetch} />
        : !rows ? <Skeleton rows={3} />
        : rows.length === 0 ? <Line>{q.trim() ? t("No chat says that.") : archived ? t("Nothing archived.") : t("No chats yet. Ask anything and it's kept here.")}</Line>
        : <Group title={archived ? t("Archived") : t("Chats")}>{rows.map((c) => <ChatRow key={c.id} c={c} agent={agent} current={current} />)}</Group>}
      {rows && next && <div className="flex justify-center"><Primary label={t("Show more chats")} variant="ghost" busy={extra.busy} disabled={extra.busy} onClick={loadMore} /></div>}
      {extra.failed && <Warn>{t("Couldn't load more chats")}</Warn>}
      {v.error && rows !== undefined && <Warn>{t("Couldn't refresh the list")}</Warn>}
    </div>
  );
}
