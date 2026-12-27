"use client";
// The agent parts of Ask AI and Ask CMO:
// - ThinkingSteps: what the AI is doing right now, step by step (Agent Thinking)
// - SourcesTrail: what it read, with dates and counts (Web Search)
// - Questionnaire: facts it needs before it can advise, one at a time, options + Other (Questionnaire)
// - RunChecklist: a long run's steps filling in, "8 of 33 left" (Agent Progress / Task List)
// The composer's working light is CSS only (.askbox.working in pages-search.css).
import { useState, type ReactNode } from "react";
import { Icon } from "./icons";

type Step = { label: string; done: boolean };

export function ThinkingSteps({ steps }: { steps?: Step[] }) {
  // One calm line at a time with typing dots.
  const list = steps?.length ? steps : [{ label: "Thinking", done: false }];
  const cur = list.find((x) => !x.done) ?? list.at(-1)!;
  return (
    <div className="askthink" aria-live="polite">
      <div className="askthink-now"><span className="asktyping" aria-hidden><i /><i /><i /></span><span className="askshimmer">{cur.label}</span></div>
    </div>
  );
}

export type Source = { label: string; detail: string; cited: boolean };
export function SourcesTrail({ sources }: { sources?: Source[] }) {
  const [open, setOpen] = useState(false);
  if (!sources?.length) return null;
  const used = sources.filter((x) => x.cited);
  const shown = used.length ? used : sources;
  return (
    <div className="asksrc">
      <button className="asksrc-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="layers" size={12} />Read {shown.length} source{shown.length === 1 ? "" : "s"}<span className="dim"> · {shown.map((x) => x.label).join(", ")}</span>
        <Icon name="chevron" size={12} />
      </button>
      {open && <div className="asksrc-list">{sources.map((x) => (
        <div key={x.label} className={x.cited ? "on" : ""}><b>{x.label}</b><span>{x.detail}</span>{x.cited ? <span className="tag">Used</span> : null}</div>
      ))}</div>}
    </div>
  );
}

export type Question = { id: string; q: string; options: string[]; why: string };
/** One question at a time. Sends [{q, a}] when the last one is answered. */
export function Questionnaire({ questions, onSend, busy }: { questions: Question[]; onSend: (items: { q: string; a: string }[]) => void; busy?: boolean }) {
  const [i, setI] = useState(0);
  const [ans, setAns] = useState<Record<string, string>>({});
  const [other, setOther] = useState<Record<string, string>>({});
  const q = questions[i]!;
  const value = (x: Question) => (ans[x.id] === "__other" ? (other[x.id] ?? "").trim() : ans[x.id] ?? "");
  const last = i === questions.length - 1;
  const ready = !!value(q);
  return (
    <div className="askq">
      <div className="askq-head"><span className="tiny dim">Question {i + 1} of {questions.length}</span>{questions.length > 1 && <div className="askq-dots">{questions.map((x, k) => <i key={x.id} className={k === i ? "on" : value(x) ? "done" : ""} />)}</div>}</div>
      <b>{q.q}</b>
      {q.why && <span className="small dim">{q.why}</span>}
      <div className="askq-opts" role="radiogroup" aria-label={q.q}>
        {q.options.map((o) => (
          <label key={o} className={ans[q.id] === o ? "on" : ""}><input type="radio" name={q.id} checked={ans[q.id] === o} onChange={() => setAns({ ...ans, [q.id]: o })} />{o}</label>
        ))}
        <label className={ans[q.id] === "__other" ? "on" : ""}><input type="radio" name={q.id} checked={ans[q.id] === "__other"} onChange={() => setAns({ ...ans, [q.id]: "__other" })} />Other
          {ans[q.id] === "__other" && <input className="input" aria-label="Your answer" autoFocus value={other[q.id] ?? ""} onChange={(e) => setOther({ ...other, [q.id]: e.target.value })} placeholder="Type your answer" style={{ marginLeft: 8, flex: 1 }} />}
        </label>
      </div>
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        {i > 0 && <button className="btn small" onClick={() => setI(i - 1)}>Previous</button>}
        {!last ? <button className="btn primary small" disabled={!ready} onClick={() => setI(i + 1)}>Next</button>
          : <button className="btn primary small" disabled={!ready || busy} onClick={() => onSend(questions.map((x) => ({ q: x.q, a: value(x) })).filter((x) => x.a))}>Send answers</button>}
      </div>
    </div>
  );
}

export type Progress = { steps: Step[]; status: "running" | "done" | "failed"; started_at: string; finished_at: string | null };
/** A long run's checklist: one line with a bar (keeps the space above the chat slim); click for the steps. */
export function RunChecklist({ title, p, doneText }: { title: string; p: Progress | null | undefined; doneText?: string }) {
  const [open, setOpen] = useState<boolean | null>(null);
  if (!p?.steps?.length) return null;
  const left = p.steps.filter((x) => !x.done).length;
  const running = p.status === "running";
  if (!running && p.finished_at && Date.now() - new Date(p.finished_at).getTime() > 10 * 60_000) return null;   // old news
  const isOpen = open ?? false;
  const cur = p.steps.find((x) => !x.done);
  return (
    <div className={`askrun ${running ? "running" : ""}`}>
      <button className="askrun-head" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)}>
        {running ? <span className="askspin" aria-hidden /> : <Icon name={p.status === "failed" ? "x" : "check"} size={14} />}
        <b>{running ? title : p.status === "failed" ? `${title}: stopped` : doneText ?? `${title}: done`}</b>
        <span className="dim">{running ? `${left} of ${p.steps.length} left${cur ? ` · ${cur.label}` : ""}` : `${p.steps.length - left} of ${p.steps.length}`}</span>
        <Icon name="chevron" size={12} />
      </button>
      {running && <div className="askrun-bar"><i style={{ width: `${Math.round(((p.steps.length - left) / p.steps.length) * 100)}%` }} /></div>}
      {isOpen && <div className="askrun-list">{p.steps.map((x, k) => (
        <div key={k} className={x.done ? "done" : x === cur && running ? "now" : ""}>{x.done ? <Icon name="check" size={12} /> : x === cur && running ? <span className="askspin sm" aria-hidden /> : <i className="askrun-dot" />}{x.label}</div>
      ))}</div>}
    </div>
  );
}

/** The slim version for the top bar: spinner, title, "14 of 22 left" and a thin bar; click for the steps. */
export function RunChip({ title, p, doneText }: { title: string; p: Progress | null | undefined; doneText?: string }) {
  const [open, setOpen] = useState(false);
  if (!p?.steps?.length) return null;
  const running = p.status === "running";
  // In the top bar a finished run shows for a minute, then makes room (Activity keeps the record).
  if (!running && (!p.finished_at || Date.now() - new Date(p.finished_at).getTime() > 60_000)) return null;
  const left = p.steps.filter((x) => !x.done).length;
  const cur = p.steps.find((x) => !x.done);
  return (
    <div className="askchip-run">
      <button aria-expanded={open} onClick={() => setOpen(!open)} title={cur && running ? cur.label : undefined}>
        {running ? <span className="askspin sm" aria-hidden /> : <Icon name={p.status === "failed" ? "x" : "check"} size={12} />}
        <span>{running ? title : p.status === "failed" ? `${title}: stopped` : doneText ?? `${title}: done`}</span>
        <span className="dim">{running ? `${left} of ${p.steps.length} left` : `${p.steps.length - left} of ${p.steps.length}`}</span>
        {running && <i className="askchip-bar"><i style={{ width: `${Math.round(((p.steps.length - left) / p.steps.length) * 100)}%` }} /></i>}
      </button>
      {open && <div className="askchip-pop">{p.steps.map((x, k) => (
        <div key={k} className={x.done ? "done" : x === cur && running ? "now" : ""}>{x.done ? <Icon name="check" size={12} /> : x === cur && running ? <span className="askspin sm" aria-hidden /> : <i className="askrun-dot" />}{x.label}</div>
      ))}</div>}
    </div>
  );
}

/** An AI reply's text. "Connect Claude or ChatGPT…" isn't a failure: show it plainly with a button to Settings › Your AI.
 *  Other errors stay red. */
export function AiText({ text, error }: { text: string; error?: boolean }) {
  if (/^Connect Claude or ChatGPT/.test(text)) return (
    <div className="asktext col" style={{ gap: 10, alignItems: "flex-start" }}>
      <span>Connect your Claude or ChatGPT and I can answer this. It takes a minute, and it's free here.</span>
      <a className="btn small" href="/settings#your-ai">Connect your AI</a>
    </div>
  );
  return <div className="asktext md" style={error ? { color: "var(--er)" } : undefined}>{md(text)}</div>;
}

/** Light markdown for replies: paragraphs, bullet and numbered lists, **bold**, *italic*, `code` and [links](url). */
function inline(s: string, k: string): ReactNode[] {
  const out: ReactNode[] = []; const re = /(\*\*[^*]+\*\*|\*[^*\s][^*]*\*|`[^`]+`|\[[^\]]+\]\([^)\s]+\))/g;
  let last = 0; let m: RegExpExecArray | null; let i = 0;
  while ((m = re.exec(s))) {
    if (m.index > last) out.push(s.slice(last, m.index));
    const t = m[0]; const key = `${k}-${i++}`;
    if (t.startsWith("**")) out.push(<strong key={key}>{t.slice(2, -2)}</strong>);
    else if (t.startsWith("`")) out.push(<code key={key}>{t.slice(1, -1)}</code>);
    else if (t.startsWith("[")) { const [, label, href] = t.match(/^\[([^\]]+)\]\(([^)]+)\)$/)!; const safe = /^(https?:|\/)/.test(href!) ? href! : "#"; out.push(<a key={key} href={safe} target={safe.startsWith("/") ? undefined : "_blank"} rel="noopener">{label}</a>); }
    else out.push(<em key={key}>{t.slice(1, -1)}</em>);
    last = m.index + t.length;
  }
  if (last < s.length) out.push(s.slice(last));
  return out;
}
/** Light markdown (headings, lists, bold, links) as the chat shows it; also Company › Knowledge's preview. */
export function Markdown({ text, className }: { text: string; className?: string }) { return <div className={className}>{md(text)}</div>; }
function md(text: string): ReactNode[] {
  const blocks: ReactNode[] = []; const lines = text.replace(/\r/g, "").split("\n"); let i = 0; let b = 0;
  while (i < lines.length) {
    const l = lines[i]!;
    if (!l.trim()) { i++; continue; }
    if (/^\s*[-*•]\s+/.test(l) || /^\s*\d+[.)]\s+/.test(l)) {
      const ordered = /^\s*\d+[.)]\s+/.test(l); const items: string[] = [];
      while (i < lines.length && (ordered ? /^\s*\d+[.)]\s+/ : /^\s*[-*•]\s+/).test(lines[i]!)) { items.push(lines[i]!.replace(/^\s*([-*•]|\d+[.)])\s+/, "")); i++; }
      const lis = items.map((x, j) => <li key={j}>{inline(x, `${b}-${j}`)}</li>);
      blocks.push(ordered ? <ol key={b++}>{lis}</ol> : <ul key={b++}>{lis}</ul>);
      continue;
    }
    const h = l.match(/^#{1,4}\s+(.*)$/);
    if (h) { blocks.push(<p key={b++} className="mdh">{inline(h[1]!, `${b}`)}</p>); i++; continue; }
    const para: string[] = [];
    while (i < lines.length && lines[i]!.trim() && !/^\s*([-*•]|\d+[.)])\s+/.test(lines[i]!) && !/^#{1,4}\s/.test(lines[i]!)) { para.push(lines[i]!); i++; }
    blocks.push(<p key={b++}>{para.flatMap((x, j) => (j ? [<br key={`br${j}`} />, ...inline(x, `${b}-${j}`)] : inline(x, `${b}-${j}`)))}</p>);
  }
  return blocks;
}
