"use client";
// Company › Memory: what the agents remember from chats (and notes added here). Every agent's chat reads these; each
// note says where it came from and can be changed or forgotten.
import { useState } from "react";
import type { MemoryNote } from "@/contracts/frame";
import { runAction, useView } from "@/lib/data/hooks";
import { t, tx } from "@/lib/i18n";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { agentOf } from "./registry";
import { Group, Line, LoadFailed, Primary, Row, Skeleton, Warn } from "./ui";

/** chief.memory's summary.standing: the pinned notes every chat gets (over: more room than usual; all still go in). */
type Standing = { count: number; chars: number; budget: number; over: boolean };

const INPUT = "h-9 w-full min-w-0 rounded-lg bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";

function sourceLine(n: MemoryNote): string {
  const agent = agentOf(n.source.agent)?.name ?? n.source.agent;
  const date = new Date(n.source.at).toLocaleDateString(undefined, { month: "short", day: "numeric" });
  if (n.source.chatId) return n.source.mine ? t("From your chat with {agent} · {date}", { agent, date }) : t("From a teammate's chat with {agent} · {date}", { agent, date });
  return n.source.mine ? t("Added by you · {date}", { date }) : t("Added by a teammate · {date}", { date });
}

function NoteRow({ n }: { n: MemoryNote }) {
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState(n.text);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const act = async (f: () => Promise<unknown>) => {
    setBusy(true); setErr("");
    try { await f(); setEditing(false); } catch (e) { setErr(e instanceof Error ? e.message : t("That didn't work · try again")); }
    setBusy(false);
  };
  if (editing) return (
    <Row label={<input aria-label={t("Note")} value={text} autoFocus onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && text.trim()) void act(() => runAction("chief.memoryEdit", { id: n.id, text: text.trim() })); if (e.key === "Escape") setEditing(false); }} className={INPUT} />}
      sub={err ? tx(err) : undefined}>
      <span className="flex items-center gap-1">
        <Primary label={t("Save note")} busy={busy} disabled={busy || !text.trim()} onClick={() => void act(() => runAction("chief.memoryEdit", { id: n.id, text: text.trim() }))} />
        <Primary label={t("Cancel")} variant="ghost" onClick={() => { setText(n.text); setEditing(false); }} />
      </span>
    </Row>
  );
  return (
    <Row label={n.text} sub={err ? tx(err) : sourceLine(n)}>
      <span className="flex items-center gap-1">
        <Primary label={n.pinned ? t("Unpin") : t("Pin")} title={n.pinned ? t("Read only when it fits the chat") : t("Read in every chat")} variant="ghost" busy={busy} disabled={busy} onClick={() => void act(() => runAction("chief.memoryPin", { id: n.id, pinned: !n.pinned }))} />
        <Primary label={t("Edit")} variant="ghost" onClick={() => setEditing(true)} />
        <Primary label={t("Forget")} variant="ghost" busy={busy} disabled={busy} onClick={() => void act(() => runAction("chief.memoryForget", { id: n.id }))} />
      </span>
    </Row>
  );
}

export function MemoryPanel() {
  const q = useView("chief.memory");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const add = async () => {
    if (!text.trim()) return;
    setBusy(true); setErr("");
    try { await runAction("chief.memoryAdd", { text: text.trim() }); setText(""); } catch (e) { setErr(e instanceof Error ? e.message : t("Couldn't save · try again")); }
    setBusy(false);
  };
  const rows = q.data?.rows;
  // The standing notes every chat gets: all of them always go in; more than usual is said here.
  const standing = (q.data?.summary as { standing?: Standing } | undefined)?.standing;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Memory")} sub={t("What your agents remember from your chats")} />
      <Group title={t("Add a note")}>
        <div className="flex items-center gap-2 py-2">
          <input aria-label={t("Add a note")} value={text} placeholder={t("We only sell to US companies")} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") void add(); }} className={INPUT} />
          <Primary label={t("Add note")} busy={busy} disabled={busy || !text.trim()} onClick={() => void add()} />
        </div>
      </Group>
      {err && <Warn>{tx(err)}</Warn>}
      {!rows ? (q.error ? <LoadFailed what={t("memory")} onRetry={q.refetch} /> : <Skeleton rows={3} />)
        : rows.length === 0 ? <Line>{t("Nothing yet. Tell any agent \"remember that …\", or add a note here.")}</Line>
        : <>
          {standing?.over && (
            <span title={t("{count} pinned notes, {chars} characters. All still go into every chat, restrictions first. Unpin what doesn't need to be in every chat.", { count: standing.count, chars: standing.chars })}>
              <Warn>{t("Too many standing rules · {count}", { count: standing.count })}</Warn>
            </span>
          )}
          {rows.some((n) => n.pinned) && <Group title={t("Pinned · in every chat")}>{rows.filter((n) => n.pinned).map((n) => <NoteRow key={n.id} n={n} />)}</Group>}
          {rows.some((n) => !n.pinned) && <Group title={t("Notes · read when they fit")}>{rows.filter((n) => !n.pinned).map((n) => <NoteRow key={n.id} n={n} />)}</Group>}
        </>}
      {!!q.data?.summary.history?.length && (
        <Group title={t("History")}>
          {q.data.summary.history.map((h) => (
            <Row key={h.id} label={<span className="text-text-tertiary line-through">{h.text}</span>}
              sub={`${h.why === "replaced" ? (h.replacedBy ? t("Replaced by: {text}", { text: h.replacedBy }) : t("Replaced")) : h.why === "ended" ? t("Ended") : t("Forgotten")} · ${new Date(h.at).toLocaleDateString(undefined, { month: "short", day: "numeric" })}`} />
          ))}
        </Group>
      )}
    </div>
  );
}
