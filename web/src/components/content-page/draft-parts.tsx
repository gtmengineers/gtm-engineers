"use client";
// Small pieces of the draft editor: a check, a comment thread, a link sentence, a source chip. (Ask a teammate: reviews.tsx.)
import { useState } from "react";
import { act, useStore } from "@/lib/store";
import type { Block, Note, Page } from "@/lib/types";

export function Check({ p, f, n }: { p: Page; f: Page["flags"][number]; n: number }) {
  const s = useStore();
  const [why, setWhy] = useState(""); const [ignore, setIgnore] = useState(false); const [fact, setFact] = useState("");
  const go = () => document.getElementById(`b-${f.blockId}`)?.scrollIntoView({ block: "center", behavior: "smooth" });
  const head = <div className="row" style={{ gap: 8 }}><span className="pin" style={{ position: "static", flex: "none", background: f.level === "red" ? "var(--bad)" : "var(--warn)" }}>{n}</span><span className={`tag ${f.level === "red" ? "bad" : "warn"}`}>{f.level === "red" ? "Required" : "Suggested"}</span> <b>{f.kind}</b></div>;
  if (f.kind === "Customer result needed") return (
    <div className="thread" onClick={go}>
      {head}
      <div>The “in practice” section needs a real result from one of your customers. We never make one up.</div>
      {s.proof.filter((x) => x.type === "case study" || x.type === "number").map((x) => <div key={x.id} className="row small" style={{ flexWrap: "nowrap" }} onClick={(e) => e.stopPropagation()}><span className="grow">{x.fact}</span><button className="btn small" onClick={() => act.answerExampleFlag(p.id, f.id, x.fact)}>Use this result</button></div>)}
      <input aria-label="[Customer] went from [before] to [after], e.g. missed renewals a year" className="input" placeholder="[Customer] went from [before] to [after]" value={fact} onChange={(e) => setFact(e.target.value)} onClick={(e) => e.stopPropagation()} />
      <div className="row"><button className="btn small primary" disabled={!fact.trim() || /\[|Brightline|Corvo/.test(fact)} onClick={() => act.answerExampleFlag(p.id, f.id, fact)}>Add your result</button><button className="btn small" onClick={() => act.removePlaceholder(p.id, f.id)}>No result yet: remove the section</button></div>
      <div className="tiny dim"><span title="We also save it to your examples. No result yet? Remove the section and add it later.">A real result from a real customer</span></div>
    </div>
  );
  return (
    <div className="thread" onClick={go}>
      {head}
      <div>{f.text}</div>
      {!ignore ? <div className="row"><button className="btn small" onClick={() => act.fixFlag(p.id, f.id)}>Fix it</button><button className="btn ghost small" onClick={() => setIgnore(true)}>Ignore</button></div>
        : <div className="col" style={{ gap: 8 }}><input aria-label="Why it's fine (kept in the history)" autoFocus className="input" placeholder="Why it's fine (kept in the history)" value={why} onChange={(e) => setWhy(e.target.value)} /><div className="row"><button className="btn small" disabled={!why.trim()} onClick={() => act.dismissFlag(p.id, f.id, why)}>Ignore</button><button className="btn ghost small" onClick={() => setIgnore(false)}>Cancel</button></div></div>}
    </div>
  );
}

export function Thread({ p, n, active, onFocus }: { p: Page; n: Note; active: boolean; onFocus: () => void }) {
  const [reply, setReply] = useState("");
  const send = () => { if (reply.trim()) { act.answerNeeds(p.id, n.id, reply); setReply(""); } };
  return (
    <div className={`thread ${active ? "active" : ""}`} onClick={onFocus}>
      {n.quote && <div className="tiny dim">“{n.quote.slice(0, 50)}{n.quote.length > 50 ? "…" : ""}”</div>}
      <div><b>You:</b> {n.text.split(" → ")[0]}{!n.blockId ? <span className="tiny dim"> (whole page)</span> : null}</div>{n.text.includes(" → ") && <div><b>You (answer):</b> {n.text.split(" → ").slice(1).join(" → ")}</div>}
      {n.status === "draft" && <div className="spread tiny dim"><span>Not sent yet</span><button className="btn ghost small" onClick={(e) => { e.stopPropagation(); act.removeNote(p.id, n.id); }}>Delete</button></div>}
      {n.status === "sent" && <div className="row tiny dim"><span className="spin" /> Your AI is on it</div>}
      {["changed", "differently", "declined", "needs", "nochange"].includes(n.status) && <div><b>Your AI:</b> {n.reply}</div>}
      {["changed", "differently", "nochange"].includes(n.status) && <div className="row" onClick={(e) => e.stopPropagation()}><button className="btn small" onClick={() => act.noteOk(n.id)}>Resolve</button><input aria-label="Reply: not quite" className="input grow" style={{ padding: "8px 12px" }} placeholder="Reply: not quite…" value={reply} onChange={(e) => setReply(e.target.value)} onKeyDown={(e) => e.key === "Enter" && send()} /></div>}
      {n.status === "declined" && <div className="row" onClick={(e) => e.stopPropagation()}><button className="btn small" onClick={() => act.forceNote(p.id, n.id)}>Change it anyway</button><button className="btn small" onClick={() => act.noteOk(n.id)}>Keep as is</button></div>}
      {n.status === "needs" && <div className="row" onClick={(e) => e.stopPropagation()}><input aria-label="Your answer" className="input grow" style={{ padding: "8px 12px" }} placeholder="Your answer" value={reply} onChange={(e) => setReply(e.target.value)} onKeyDown={(e) => e.key === "Enter" && send()} /><button className="btn small" disabled={!reply.trim()} onClick={send}>Reply</button></div>}
      {n.ruleOffered && n.status !== "draft" && <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={(e) => { e.stopPropagation(); act.makeRule(n.text); }}>Apply to every page from now on</button>}
    </div>
  );
}

export function Sentence({ t }: { t: string }) { const [pre, anchor, post] = t.split(/\[|\]/); return <>{pre}{anchor ? <mark>{anchor}</mark> : null}{post}</>; }

export function SourceChip({ b }: { b: Block }) {
  const s = useStore();
  const ex = b.source ? undefined : s.proof.find((x) => b.text.includes(x.fact.replace(/\.$/, "")));
  const label = b.source ?? (ex ? s.proofSources.find((x) => x.id === ex.sourceId)?.label : undefined);
  if (!label) return null;
  return <div className="srcchip" contentEditable={false}>Your example · {label}</div>;
}
