"use client";
// The AI panel, shared by tables, plays and Home: the conversation, questions as chips,
// the plan card, run reports with their next steps, and the composer. It runs on the customer's Claude or ChatGPT.
import { AiText } from "@/components/ask-ui";
import { cents } from "@/lib/money";
import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";

export type Action = { id: string; label: string; client?: boolean };
export type Item = { kind: string; estimate?: { usd: number; rows: number } | null; text?: string; question?: string; why?: string; summary?: string; columns?: { key: string; name: string; kind: string }[]; estimate_note?: string; error?: boolean; actions?: Action[]; lines?: string[]; table_id?: string; test?: boolean; /** The run ended with errors (named in text). */ failed?: boolean };
type Thread = { status: string; pending: { name: string; input: any } | null; items: Item[] };

export const KIND: Record<string, [string, string, string]> = {
  input: ["T", "", "Imported"], formula: ["ƒ", "", "Formula"], enrichment: ["◆", "data", "Data"], waterfall: ["◆", "data", "Waterfall"],
  ai: ["✦", "ai", "AI writes"], judge: ["✦", "ai", "AI judges"], research: ["◎", "data", "Web research"], branch: ["⑂", "", "Split"], action: ["→", "", "Action"],
};
/** Same as the server's readable(): a condition in plain words. */
export function readable(expr: string | null | undefined): string {
  if (!expr) return "";
  // Fit's verdicts read as what Fit decided ("Fit kept the company"), not "fit is keep" (2 Dec).
  const said: Record<string, string> = { keep: "kept", drop: "dropped", unsure: "wasn't sure about" };
  expr = expr.replace(/\{\{\s*([\w]+)\.verdict\s*\}\}\s*===\s*'(keep|drop|unsure)'/g, (_, k, v) => `${k === "fit" ? "Fit" : k} ${said[v]} the company`);
  return expr
    .replace(/!!\{\{\s*([\w]+)(?:\.([\w]+))?\s*\}\}/g, (_, k, f) => `has ${k}${f && !["label", "verdict", "name", "email"].includes(f) ? ` ${f}` : ""}`)
    .replace(/\{\{\s*([\w]+)(?:\.[\w.]+)?\s*\}\}/g, "$1")
    .replace(/\s*!==\s*/g, " is not ").replace(/\s*===\s*/g, " is ").replace(/\s*&&\s*/g, " and ").replace(/\s*\|\|\s*/g, " or ")
    .replace(/'/g, "").replace(/_/g, " ").replace(/[()]/g, "").replace(/\s+/g, " ").trim();
}
export const post = (url: string, body: unknown, method = "POST") => fetch(url, { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).then(async (r) => ({ ok: r.ok, j: await r.json() }));

const SAID = new Set<string>();
/** The writer's own "my tools didn't connect / restart the server" replies, and raw server errors: never shown to a
 *  customer as they are. The panel says it plainly and offers Retry. */
const INTERNAL_ERR = /(tools?\b[^.]{0,40}didn[’']?t connect|restart (the )?(pipeline|server|worker)|pipeline (server|workspace)|\bMCP\b|ECONN|fetch failed|stack trace|timed? ?out after|Internal Server Error|status code 5\d\d)/i;
export const CANT_REACH = "Can't reach your AI right now.";
const DEFAULT_INTRO = /^Tell me who you want to reach\. I will ask about anything unclear, show you a plan, then build the table\.$/;

export function AgentPanel({ threadId, tableId, refreshKey, prefill, say, example, placeholder, approveLabel = "Build it", autoSend, intro, onClose, onClientAction, onChanged, onPending, onThread }: {
  threadId: string;
  intro?: string;                           // replaces the new-table intro on a table that already has rows
  autoSend?: string;                        // a new table's first ask (Tables › Build table): sent once if nothing's been said
  tableId?: string;                         // where the report's server-side buttons act, unless the report names its own table
  refreshKey?: string | number | null;      // change it to reload (e.g. a run finished)
  prefill?: { text: string; n: number } | null;
  say?: { text: string; n: number } | null;  // send this now (a starter chip outside the panel)
  example?: string;
  placeholder?: string;
  approveLabel?: string;
  onClose?: () => void;
  onClientAction?: (a: Action, item: Item) => void;
  onChanged?: () => void;
  onPending?: () => void;
  onThread?: (t: { spoke: boolean; pending: string | null }) => void;  // where the conversation is (the guide's step strip)
}) {
  const [thread, setThread] = useState<Thread | null>(null);
  const [busy, setBusy] = useState(false);
  const [draft, setDraft] = useState("");
  const [picked, setPicked] = useState<string[]>([]);
  const [err, setErr] = useState<string | null>(null);
  const feedRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const load = useCallback(async () => { const r = await fetch(`/api/outbound/agent/${threadId}`, { cache: "no-store" }); if (r.ok) setThread(await r.json()); }, [threadId]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => { if (refreshKey != null) { const t = setTimeout(load, 600); return () => clearTimeout(t); } }, [refreshKey, load]);
  useEffect(() => { if (thread?.pending) onPending?.(); }, [thread?.pending]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { feedRef.current?.scrollTo({ top: feedRef.current.scrollHeight, behavior: "smooth" }); }, [thread?.items.length, busy]);
  const autoSent = useRef(false);
  useEffect(() => { if (autoSend && thread && !autoSent.current && !thread.items.some((i) => i.kind === "user")) { autoSent.current = true; send({ text: autoSend }); } }, [thread, autoSend]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (prefill) { setDraft(prefill.text); setTimeout(() => inputRef.current?.focus(), 0); } }, [prefill]);
  // A starter ask is sent once, even if the panel mounts twice (dev re-runs effects) or re-renders.
  useEffect(() => { if (!say?.text || busy) return; const k = `${threadId}:${say.n}`; if (SAID.has(k)) return; SAID.add(k); send({ text: say.text }); }, [say?.n]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (thread) onThread?.({ spoke: thread.items.some((i) => i.kind === "user"), pending: thread.pending?.name ?? null }); }, [thread]); // eslint-disable-line react-hooks/exhaustive-deps

  async function send(body: any) {
    setBusy(true); setErr(null); setPicked([]); setDraft("");
    try {
      const { ok, j } = await post(`/api/outbound/agent/${threadId}`, body);
      if (!ok) setErr(INTERNAL_ERR.test(String(j.error ?? "")) || !j.error ? CANT_REACH : j.error); else setThread(j);
    } catch { setErr(CANT_REACH); }
    setBusy(false);
    onChanged?.();
  }
  // Paperclip: a CSV or text file goes with the message, read in the browser.
  const [att, setAtt] = useState<{ name: string; note: string } | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  async function attach(f: File) {
    const { readAttachment, attachNote } = await import("./outbound-chat");
    if (f.size > 5_000_000) return setErr("Up to 5 MB");
    const a = await readAttachment(f);
    // In a table the file's rows aren't imported from here: the Assistant reads the first ones.
    setAtt({ name: f.name, note: a.kind === "csv" ? `(Attached ${a.name}: ${a.rows!.length} rows, columns ${a.head!.join(", ")}. First rows: ${JSON.stringify(a.rows!.slice(0, 20))})`.slice(0, 4000) : attachNote(a) });
  }
  function submit() {
    const text = [draft.trim(), att?.note].filter(Boolean).join("\n\n");
    if (!text || busy) return;
    setAtt(null);
    const p = thread?.pending?.name;
    send(p === "ask_user" ? { answer: text } : p === "propose_plan" ? { approve: false, feedback: text } : { text });
  }
  async function act(a: Action, it: Item) {
    if (a.client) return onClientAction?.(a, it);
    setBusy(true); setErr(null);
    const { ok, j } = await post(`/api/outbound/actions`, { table_id: it.table_id ?? tableId, action: a.id, label: a.label });
    if (!ok) setErr(j.error);
    setBusy(false);
    load(); onChanged?.();
  }

  const pending = thread?.pending;
  const spoke = thread?.items.some((i) => i.kind === "user");
  // A report's buttons only while it's the latest thing said; after you act or send, its counts are out of date.
  const latest = thread ? thread.items.findLastIndex((i) => i.kind !== "activity") : -1;
  const lastReport = thread ? thread.items.findLastIndex((i) => i.kind === "report") : -1;
  // The latest run keeps its buttons (Retry, Resume, Send) while nothing new was asked after it: the assistant's own
  // reply below the card used to hide them (2 Dec: no way to retry a failed run).
  const actionable = (i: number) => !!thread && i === lastReport && thread.items.slice(i + 1).every((x) => x.kind === "assistant" || x.kind === "activity");
  const lastUser = thread?.items.findLast((i) => i.kind === "user")?.text;
  const isErr = (it: Item) => (it.kind === "assistant" && INTERNAL_ERR.test(it.text ?? "")) || (it.kind === "activity" && !!it.error && INTERNAL_ERR.test(it.text ?? ""));
  const lastErr = thread ? thread.items.findLastIndex(isErr) : -1;
  const retry = (
    <div className="pl-cant"><span className="row" style={{ gap: 8 }}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden><circle cx="12" cy="12" r="9" /><path d="M12 8v5M12 16h.01" strokeLinecap="round" /></svg>{CANT_REACH}</span>
      {lastUser && <button type="button" className="btn small" disabled={busy} onClick={() => send({ text: lastUser })}>Retry</button>}</div>
  );
  return (
    <>
      <header><span>Assistant</span><span className="row" style={{ gap: 8 }}><span className="tiny dim">{pending?.name === "propose_plan" ? "Waiting for your approval" : pending ? "Waiting for your answer" : ""}</span>{onClose && <button className="btn ghost small" aria-label="Close panel" onClick={onClose}>✕</button>}</span></header>
      <div className="pl-feed" ref={feedRef}>
        {(thread?.items ?? []).map((it, i) => {
          if (it.kind === "user") {
            // The same ask sent twice in a row (a double click, an old double send) shows once.
            const prev = thread!.items.slice(0, i).findLast((x) => x.kind !== "activity");
            if (prev?.kind === "user" && prev.text === it.text) return null;
            return <div key={i} className="pl-you">{it.text}</div>;
          }
          // A failed turn shows once, plainly, with Retry; an older failure that was retried drops out.
          if (isErr(it)) return i === lastErr && i === latest ? <div key={i}>{retry}</div> : null;
          if (it.kind === "assistant" && intro && DEFAULT_INTRO.test(it.text ?? "")) return <div key={i}><AiText text={intro} /></div>;
          if (it.kind === "assistant") return <div key={i}><AiText text={it.text ?? ""} /></div>;
          if (it.kind === "activity") return <div key={i} className={`pl-act ${it.error ? "err" : ""}`}>· {it.text}</div>;
          if (it.kind === "question") return <div key={i} className="pl-q">{it.question}<span className="why">{it.why}</span></div>;
          // Older results shrink to one line; only the latest keeps its detail and buttons.
          if (it.kind === "report" && i !== lastReport) return <div key={i} className="pl-act">· {it.test ? "Test" : "Run"} finished · {it.text}</div>;
          // The latest result: one line (the page shows the records), its detail on hover, next steps as suggestions.
          if (it.kind === "report") return (
            <div key={i} className="pl-report" title={it.lines?.join("\n")}>
              <div className="small"><b style={it.failed ? { color: "var(--er)" } : undefined}>{it.failed ? (it.test ? "Test had errors" : "Run had errors") : it.test ? "Test finished" : "Run finished"}</b> · {it.text}</div>
              {actionable(i) && !!it.actions?.length && <div className="pl-chips">{it.actions.map((a) => <button key={a.id} type="button" className="chip" disabled={busy} onClick={() => act(a, it)}>{a.label.replace(/\ba sequencer\b/, "your sending tool")}</button>)}</div>}
            </div>
          );
          if (it.kind === "plan") return (
            <div key={i} className="pl-plan">
              <div>Plan</div>
              <div style={{ display: "block" }}>{it.summary}</div>
              {(it.columns ?? []).map((c) => <div key={c.key}><span>{c.name}</span><span className="tiny dim">{(KIND[c.kind] ?? KIND.input)[2]}</span></div>)}
              <p>{it.estimate_note}{it.estimate ? <span className="dim"> · up to {cents(it.estimate.usd)} for {it.estimate.rows} rows</span> : null}</p>
            </div>
          );
          return null;
        })}
        {busy && <div className="pl-act"><span className="pl-spin" />Working…</div>}
        {err && (err === CANT_REACH ? retry : <div className="pl-act err">{err}</div>)}
      </div>
      <div className="pl-controls">
        {!busy && !spoke && !pending && example && <div className="pl-chips"><button type="button" className="chip" onClick={() => send({ text: example })}>{example}</button></div>}
        {!busy && pending?.name === "ask_user" && (
          <div className="pl-chips">
            {pending.input.options.map((o: string) => (
              <button key={o} type="button" className="chip" aria-pressed={pending.input.multi ? picked.includes(o) : false}
                onClick={() => (pending.input.multi ? setPicked((p) => (p.includes(o) ? p.filter((x) => x !== o) : [...p, o])) : send({ answer: o }))}>{o}</button>
            ))}
            {pending.input.multi && <button type="button" className="btn primary small" disabled={!picked.length} onClick={() => send({ answer: picked.join(", ") })}>Continue</button>}
          </div>
        )}
        {!busy && pending?.name === "propose_plan" && (
          <div className="row"><button type="button" className="btn primary grow" style={{ justifyContent: "center" }} onClick={() => send({ approve: true })}>{approveLabel}</button><button type="button" className="btn" onClick={() => inputRef.current?.focus()}>Change it</button></div>
        )}
        {att && <span className="lp-att"><span>{att.name}</span><button aria-label="Remove file" onClick={() => setAtt(null)}>✕</button></span>}
        <div className="pl-compose">
          <button type="button" className="helpbtn" aria-label="Attach a file" title="Attach a CSV or text file" disabled={busy} onClick={() => fileRef.current?.click()}><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><path d="M21 11.5 12.5 20a5.5 5.5 0 0 1-7.8-7.8l8.5-8.5a3.7 3.7 0 0 1 5.2 5.2l-8.5 8.5a1.8 1.8 0 0 1-2.6-2.6L15 7" /></svg></button>
          <input ref={fileRef} type="file" hidden accept=".csv,.txt,.md,text/csv,text/plain,text/markdown" onChange={(e) => { const f = e.target.files?.[0]; if (f) attach(f); e.target.value = ""; }} />
          <input ref={inputRef} className="input" aria-label="Message the AI" value={draft} disabled={busy} onChange={(e) => setDraft(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") submit(); }}
            placeholder={pending?.name === "ask_user" ? "Or type your own answer" : pending?.name === "propose_plan" ? "What should change?" : placeholder ?? "Ask for a change"} />
          <button type="button" className={`btn ${draft.trim() || att ? "primary" : ""}`} disabled={busy || (!draft.trim() && !att)} onClick={submit}>Send</button>
        </div>
      </div>
    </>
  );
}

export function Side({ children }: { children: ReactNode }) {
  return <aside className="pl-side">{children}</aside>;
}
