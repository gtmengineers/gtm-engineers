"use client";
import { useEffect, useState } from "react";
import { CheckChips } from "@/components/ui";
import { post } from "@/components/outbound-agent";

type Enrichment = { kind: string; label: string; column: string; gives: string; example: string };
type Suggestion = { id: string; title: string; reason: string; kinds: string[]; question?: string; adds: string };
/** Enrich the picked rows. The Assistant reads them first (fit and its reasons, what's empty, the signals, your ICP) and
 *  proposes what to do next, each with a reason; you pick one and approve. The plain list sits under "More". */
export function EnrichPanel({ tableId, rows, onClose, onRan, closeLabel }: { tableId: string; rows: string[]; onClose: () => void; onRan: () => void; closeLabel: string }) {
  const [s, setS] = useState<{ said: string; suggestions: Suggestion[]; more: Enrichment[] } | null>(null);
  const [pick, setPick] = useState<Suggestion | null>(null);
  const [more, setMore] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);
  const [question, setQuestion] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState<string | null>(null);
  const key = rows.join(",");
  useEffect(() => {
    setS(null); setPick(null); setDone(null); setErr(null);
    post("/api/outbound/enrich", { action: "suggest", table_id: tableId, row_ids: rows }).then(({ ok, j }) => {
      if (!ok) { setErr(j.error); return; }
      setS(j); setPick(j.suggestions[0] ?? null);
    }).catch(() => setErr("Couldn't read the rows"));
  }, [tableId, key]); // eslint-disable-line react-hooks/exhaustive-deps
  const n = rows.length;
  const chosen = (s?.more ?? []).filter((e) => picked.includes(e.kind));
  const plan = more ? (chosen.length ? { kinds: picked, question, adds: chosen.map((c) => (c.kind === "custom" && question.trim() ? question.trim() : c.column)).join(", ") } : null) : pick ? { kinds: pick.kinds, question: pick.question, adds: pick.adds } : null;
  async function go() {
    if (!plan) return;
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/enrich", { table_id: tableId, row_ids: rows, kinds: plan.kinds, question: plan.question });
    setBusy(false);
    if (!ok) return setErr(j.error);
    setDone(plan.adds); onRan();
  }
  return (
    <>
      <header><span>Enrich {n} {n === 1 ? "row" : "rows"}</span><button className="btn ghost small" onClick={onClose}>{closeLabel}</button></header>
      <div className="pl-feed">
        {done ? (
          <div className="col" style={{ gap: 12 }}>
            <div className="pl-report"><div className="small"><b>Adding {done}</b> to {n} {n === 1 ? "row" : "rows"}. Cells fill in as they come back; click one to see why and where it came from.</div></div>
            <div className="row"><button className="btn small" onClick={() => { setDone(null); setPicked([]); setQuestion(""); }}>Do something else</button><button className="btn ghost small" onClick={onClose}>Done</button></div>
          </div>
        ) : !s ? (err ? <div className="pl-act err">{err}</div> : <div className="pl-act"><span className="pl-spin" />Reading the {n} you picked…</div>) : (
          <>
            <div>{s.said}</div>
            {!more && <div className="ob-sugs" role="radiogroup" aria-label="Suggested next steps">{s.suggestions.map((x) => (
              <button key={x.id} type="button" role="radio" aria-checked={pick?.id === x.id} className={`ob-sug ${pick?.id === x.id ? "on" : ""}`} onClick={() => setPick(x)}>
                <b>{x.title}</b><span className="small dim">{x.reason}</span><span className="tiny">Adds: {x.adds}</span>
              </button>))}</div>}
            <button type="button" className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setMore(!more)}>{more ? "Back to suggestions" : "More: email, phone, news, tech stack, funding, your own question"}</button>
            {more && <>
              <CheckChips label="Enrich with" value={picked} onChange={setPicked} options={s.more.map((e) => ({ value: e.kind, label: e.label, hint: `${e.gives} · e.g. ${e.example}` }))} />
              {picked.includes("custom") && <input aria-label="Do they sell to enterprises?" className="input" autoFocus placeholder="Write your question" value={question} onChange={(e) => setQuestion(e.target.value)} />}
              {chosen.map((c) => <div key={c.kind} className="tiny dim"><b style={{ color: "var(--ink)" }}>{c.kind === "custom" && question.trim() ? question.trim() : c.column}</b> · {c.gives} · e.g. {c.example}</div>)}
            </>}
            {plan && <p className="tiny dim" style={{ margin: 0 }}>Runs on the {n} selected {n === 1 ? "row" : "rows"} only. Misses show as “No data found”. Nothing runs until you approve.</p>}
            {err && <div className="pl-act err">{err}</div>}
          </>
        )}
      </div>
      {!done && s && <div className="pl-controls"><button type="button" className="btn primary" style={{ justifyContent: "center" }} disabled={busy || !plan || (plan.kinds.includes("custom") && !plan.question?.trim())} onClick={go}>{busy ? "Starting…" : `Approve · run on ${n} ${n === 1 ? "row" : "rows"}`}</button></div>}
    </>
  );
}
