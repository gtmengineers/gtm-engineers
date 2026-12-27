"use client";
import { everyVisible } from "@/lib/poll";
// The Ask pane shared by LinkedIn › Ask AI and Ask CMO.
// One slim bar on top (name, updated, the read as a chip, run chips, quiet actions); the conversation fills the panel and
// only it scrolls; the composer sits at the bottom.
// Every AI turn carries the agent's name and avatar; an
// optional `intro` is the agent's own opening message (a greeting, or the review as a card) at the top of the conversation,
// with starter questions as chips under it; `chatAlways` lets people chat before there's a read.
import Link from "next/link";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { Shell } from "@/components/shell";
import { Empty, PageHeader, SkelTable } from "@/components/ui";
import { Icon } from "@/components/icons";
import { AiText, Questionnaire, RunChip, SourcesTrail, ThinkingSteps, type Progress, type Question, type Source } from "@/components/ask-ui";

export type PaneAction = { id: string; kind: string; label: string; args: Record<string, any>; status?: "done" | "declined" };
export type PaneMsg = { id: string; role: "me" | "ai"; text: string; actions?: PaneAction[]; at: string; pending?: boolean; error?: boolean; used?: string[];
  steps?: { label: string; done: boolean }[]; sources?: Source[]; questions?: Question[]; answered?: boolean };
export type PaneData<R> = { read: R; hasNumbers: boolean; status: string; error: string | null; at: string | null; messages: PaneMsg[]; progress?: Record<string, Progress> };

type Starter = { title: string; sub: string; ask: string };
const day = (iso: string | null | undefined) => (iso ? new Date(iso).toLocaleDateString("en-US", { day: "numeric", month: "short" }) : "");

export function AskPane<R extends { writtenAt: string | null }>(p: {
  endpoint: string; title: string; placeholder: string; hint?: string; readWord?: string;
  starters: Starter[] | ((d: PaneData<R>) => Starter[]);
  chip?: (d: PaneData<R>) => ReactNode;               // the read in one line
  full?: (d: PaneData<R>, rewrite: () => void) => ReactNode;  // the read, open
  /** The agent's opening message, posted at the top of the conversation (always shown). */
  intro?: (d: PaneData<R>, rewrite: () => void) => ReactNode;
  /** Name on the AI's turns ("AI CMO"). */
  aiName?: string;
  /** Chat even when there are no numbers for a read yet (the intro says why). */
  chatAlways?: boolean;
  /** The top bar's write button: its label, or null to hide it. Default "Rewrite the {readWord}". */
  rewriteLabel?: (d: PaneData<R>) => string | null;
  runs?: { kind: string; title: string; doneText: string }[];
  extraButtons?: (d: PaneData<R>, post: (b: unknown) => Promise<boolean>) => ReactNode;
  empty: { title: string; text: string; action?: ReactNode };
  /** Client-side actions (add to a plan…). Return ids for Undo, if any. */
  run?: (a: PaneAction) => Promise<string[] | void> | string[] | void;
  undo?: (ids: string[]) => void;
  cost?: (a: PaneAction) => ReactNode;
  saveFacts?: (facts: string[]) => void;
}) {
  const [d, setD] = useState<PaneData<R> | null>(null);
  const [err, setErr] = useState("");
  const [msg, setMsg] = useState("");
  const [showRead, setShowRead] = useState<boolean | null>(null);
  const [undo, setUndo] = useState<Record<string, string[]>>({});
  const scroller = useRef<HTMLDivElement>(null);
  const box = useRef<HTMLTextAreaElement>(null);
  const pinned = useRef(true);
  const first = useRef(true);
  const load = useCallback(() => fetch(p.endpoint, { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject(r.status))).then(setD).catch(() => setErr("Couldn't load this. Try again in a moment.")), [p.endpoint]);
  useEffect(() => { void load(); }, [load]);
  // ?q= puts a question in the box, ready to send; nothing is sent for you.
  useEffect(() => { const q = new URLSearchParams(location.search).get("q"); if (q) setMsg(q.slice(0, 2000)); }, []);
  useEffect(() => { const el = box.current; if (el && msg && !el.style.height) { el.style.height = "auto"; el.style.height = `${Math.min(200, el.scrollHeight)}px`; } }, [msg, d]);
  const waiting = !!d && (d.status === "writing" || d.messages.some((m) => m.pending));
  const running = !!d && Object.values(d.progress ?? {}).some((x) => x.status === "running");
  useEffect(() => { if (!waiting && !running) return; return everyVisible(() => void load(), 1500); }, [waiting, running, load]);
  const lastId = d?.messages.at(-1)?.id; const lastPending = d?.messages.at(-1)?.pending;
  // Open at the latest message; with no conversation yet, stay at the top where the read is.
  useEffect(() => { const el = scroller.current; if (!el || !pinned.current || !d?.messages.length) return; el.scrollTo({ top: el.scrollHeight, behavior: first.current ? "auto" : "smooth" }); first.current = false; }, [d?.messages.length, lastId, lastPending]);

  const post = async (body: unknown) => { const r = await fetch(p.endpoint, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }); await load(); return r.ok; };
  const send = async (text: string) => { const t = text.trim(); if (!t || waiting) return; setMsg(""); if (box.current) box.current.style.height = "auto"; setShowRead(false); pinned.current = true; await post({ message: t }); };
  const answer = async (m: PaneMsg, items: { q: string; a: string }[]) => { p.saveFacts?.(items.map((x) => `${x.q.replace(/\?$/, "")}: ${x.a}`)); await post({ answers: { msg: m.id, items } }); };
  const act = async (m: PaneMsg, a: PaneAction) => { const ids = await p.run?.(a); if (ids && ids.length) setUndo((u) => ({ ...u, [a.id]: ids })); await post({ decide: { msg: m.id, action: a.id, status: "done" } }); };

  if (err || !d || (!d.hasNumbers && !p.chatAlways)) return (
    <Shell>
      <PageHeader title={p.title} sub={p.hint} />
      {err ? <Empty title={`${p.title} didn't load`} text={err} /> : !d ? <SkelTable rows={6} cols={5} /> : <Empty icon="sparkles" title={p.empty.title} text={p.empty.text} action={p.empty.action} />}
    </Shell>
  );
  const open = !!p.full && (showRead ?? !d.messages.length);
  const starters = typeof p.starters === "function" ? p.starters(d) : p.starters;
  const rewrite = () => void post({ rewrite: true });
  const word = p.readWord ?? "read";
  const writeLabel = p.rewriteLabel ? p.rewriteLabel(d) : `Rewrite the ${word}`;
  const who = (pending?: boolean) => (
    <div className="askwho"><span className={`askavatar ${pending ? "live" : ""}`} aria-hidden><Icon name="sparkles" size={13} /></span><b>{p.aiName ?? "AI"}</b></div>
  );
  return (
    <Shell>
      <div className="askpage">
        <div className="asktop">
          <div className="asktop-l">
            <h1>{p.title}</h1>
            {writeLabel !== null && (d.read.writtenAt || d.at) && <span className="dim">Updated {day(d.read.writtenAt ?? d.at)}</span>}
            {p.chip && p.full && <button className="askread-chip" aria-expanded={open} onClick={() => setShowRead(!open)} title={open ? `Hide the ${word}` : `Show the full ${word}`}>{p.chip(d)}<Icon name="chevron" size={12} /></button>}
            {(p.runs ?? []).map((r) => <RunChip key={r.kind} title={r.title} doneText={r.doneText} p={d.progress?.[r.kind]} />)}
          </div>
          <div className="asktop-r">
            {p.extraButtons?.(d, post)}
            <Link className="btn ghost small" href="/activity">See what ran</Link>
            {writeLabel !== null && <button className="btn ghost small" disabled={d.status === "writing"} onClick={rewrite} title={`Writes the ${word} from this month's numbers, on your own AI`}>{d.status === "writing" ? "Writing…" : writeLabel}</button>}
          </div>
        </div>
        <div className="askscroll" ref={scroller} onScroll={(e) => { const el = e.currentTarget; pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80; }}>
          {open && p.full && <div className="col askreadfull" style={{ gap: 20 }}>{p.full(d, rewrite)}</div>}
          <div className="askchat">
            {p.intro && <div className="askai askintro">{who(d.status === "writing")}{p.intro(d, rewrite)}</div>}
            {d.messages.length === 0 && (p.intro ? (
              <div className="askchips" role="group" aria-label="Try asking">{starters.map((x) => <button key={x.title} className="askchipq" title={x.ask} disabled={waiting} onClick={() => send(x.ask)}>{x.title}</button>)}</div>
            ) : (
              <div className="askstarters">{starters.map((x) => <button key={x.title} className="askstarter" title={x.ask} disabled={waiting} onClick={() => send(x.ask)}><b>{x.title}</b><span>{x.sub}</span></button>)}</div>
            ))}
            {d.messages.map((m) => m.role === "me" ? <div key={m.id} className="askme">{m.text}</div> : (
              <div key={m.id} className="askai">
                {who(m.pending)}
                {m.pending ? <ThinkingSteps steps={m.steps} /> : <AiText text={m.text} error={m.error} />}
                {!m.pending && m.sources?.length ? <SourcesTrail sources={m.sources} /> : null}
                {!m.pending && m.questions?.length ? (m.answered ? <div className="askdone"><Icon name="check" size={14} />Answered</div> : <Questionnaire questions={m.questions} busy={waiting} onSend={(items) => answer(m, items)} />) : null}
                {m.actions?.map((a) => a.status === "done" ? (
                  <div key={a.id} className="askdone"><Icon name="check" size={14} />{a.label}
                    {undo[a.id]?.length && p.undo ? <button className="linkbtn small" onClick={() => { p.undo!(undo[a.id]!); setUndo((u) => ({ ...u, [a.id]: [] })); }}>Undo</button> : null}
                    {a.kind === "make_card" && <Link className="small" href="/board">Open Your turn</Link>}
                  </div>
                ) : a.status === "declined" ? null : (
                  <div key={a.id} className="row" style={{ gap: 8, flexWrap: "wrap" }}>
                    <button className="btn primary small" onClick={() => act(m, a)}>{a.label}{p.cost?.(a)}</button>
                    <button className="btn small" onClick={() => post({ decide: { msg: m.id, action: a.id, status: "declined" } })}>Not now</button>
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>
        <div className="askdock">
          <div className={`askbox ${waiting ? "working" : ""}`}>
            <label htmlFor="askmsg" className="sr-only">Message</label>
            <textarea id="askmsg" ref={box} rows={1} placeholder={p.placeholder} value={msg}
              onChange={(e) => { setMsg(e.target.value); e.target.style.height = "auto"; e.target.style.height = `${Math.min(200, e.target.scrollHeight)}px`; }}
              onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void send(msg); } }} />
            <button className="asksend" aria-label="Send" title="Send" disabled={!msg.trim() || waiting} onClick={() => send(msg)}><Icon name="arrow" size={16} /></button>
          </div>
          <div className="tiny dim" style={{ textAlign: "center" }}>Answers come from your own numbers</div>
        </div>
      </div>
    </Shell>
  );
}
