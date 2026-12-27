"use client";
// Plan a list: the steps after the pull, in order. Fit (criteria → 1% sample → the rest), facts,
// segments, then people on two paths (LinkedIn, or built from their own site). Every paid button carries its credits.
import Link from "next/link";
import { useEffect, useState } from "react";
import { post } from "@/components/outbound-agent";
import { ErrorLine } from "@/components/ui";
import { cents } from "@/lib/money";

const n = (x: number) => (x ?? 0).toLocaleString("en-US");
const cr = (x: number) => cents(x);
type Ex = { name: string; reason: string; p: number };
export type StepsData = {
  fit: null | { criteria: string[]; agreed: boolean; key: string | null; sample: { size: number; credits: number; ran: boolean; done?: number; running?: number; keep?: number; unsure?: number; drop?: number; stale?: boolean; examples?: Record<"keep" | "unsure" | "drop", Ex[]> }; rest: null | { total: number; left: number; credits: number; done: number; running: number; keep: number; unsure: number; drop: number } };
  facts: null | { id: string; name: string; kind: string; question: string; key: string | null; rows: number; credits: number; filled?: number; running?: number; done?: number }[];
  people: null | { rows: number; linkedin: number; site: number; no_domain: number; off_pct: number; generic: boolean; generic_default: boolean; local: boolean; credits: number; ran: boolean; from_linkedin?: number; from_site?: number; generic_found?: number; found?: number; running?: number; none?: number; routed?: number };
};

/** Something still running on the table: the page polls until it settles. */
export const stepsRunning = (s: StepsData | null) => !!s && (!!s.fit?.sample?.running || !!s.fit?.rest?.running || !!s.facts?.some((f) => f.running) || !!s.people?.running);

export function PlanSteps({ planId, tableId, steps, onSteps }: { planId: string; tableId: string; steps: StepsData; onSteps: (s: StepsData) => void }) {
  const [busy, setBusy] = useState<string | null>(null); const [err, setErr] = useState<string | null>(null);
  const fit = steps.fit;
  const [text, setText] = useState(fit?.criteria.join("\n") ?? "");
  const [generic, setGeneric] = useState<boolean>(steps.people?.generic ?? steps.people?.generic_default ?? false);
  useEffect(() => { setText(fit?.criteria.join("\n") ?? ""); }, [fit?.criteria.join("\n")]); // eslint-disable-line react-hooks/exhaustive-deps
  async function act(key: string, body: any) {
    setBusy(key); setErr(null);
    const { ok, j } = await post("/api/outbound/plan", { id: planId, ...body });
    setBusy(null);
    if (!ok) return setErr(j.error);
    if (j.steps) onSteps(j.steps);
  }
  const edited = !!fit && text.split("\n").map((s) => s.trim()).filter(Boolean).join("\n") !== fit.criteria.join("\n");
  async function sample() {
    if (!fit?.agreed || edited) { setBusy("sample"); const { ok, j } = await post("/api/outbound/plan", { id: planId, action: "save_criteria", criteria: text.split("\n") }); if (!ok) { setBusy(null); return setErr(j.error); } }
    await act("sample", { action: "sample" });
  }
  const sm = fit?.sample; const rest = fit?.rest;
  const p = steps.people;

  return (
    <div className="col" style={{ gap: 12 }}>
      {/* 4. Fit */}
      <div className="card col pl-step" style={{ gap: 10 }}>
        <div className="row pl-stephead"><span className="tiny dim ob-k">Fit</span><span className="grow" />{rest && !rest.left && !rest.running ? <span className="tag good">Done</span> : null}</div>
        {!fit ? <div className="row" style={{ gap: 10, flexWrap: "wrap" }}><span className="small">Your Claude writes the fit criteria from this plan. You edit them, then a 1% sample is scored first.</span><span className="grow" />
          <button className="btn primary" disabled={!!busy} onClick={() => act("crit", { action: "criteria" })}>{busy === "crit" ? "Writing…" : "Write fit criteria"}</button></div> : <>
          <label className="col small" style={{ gap: 4 }}><span className="dim" title="One per line. A row is kept only if it meets all of them.">Criteria · one per line</span>
            <textarea className="input" rows={Math.min(8, Math.max(3, text.split("\n").length))} value={text} onChange={(e) => setText(e.target.value)} aria-label="Fit criteria" /></label>
          <div className="row" style={{ gap: 8, flexWrap: "wrap", alignItems: "center" }}>
            {(!sm?.ran || sm.stale || edited) && <button className="btn primary" disabled={!!busy || !text.trim()} title="1% of the list, 20 to 100 rows, scored against these criteria" onClick={sample}>{busy === "sample" ? "Starting…" : `Score ${n(sm?.size ?? 20)}-row sample · ${cr(sm?.credits ?? 1)}`}</button>}
            {sm?.stale && !edited && <span className="tiny dim">Criteria changed: score the sample again</span>}
            {sm?.ran && !!sm.running && <span className="small dim">Scoring the sample… {n(sm.done ?? 0)} of {n(sm.size)}</span>}
          </div>
          {sm?.ran && !sm.running && !!sm.done && <div className="ob-verdicts">
            {(["keep", "unsure", "drop"] as const).map((v) => <div key={v} className="col" style={{ gap: 4 }}>
              <span className="row" style={{ gap: 6, alignItems: "baseline" }}><span className={`tag ${v === "keep" ? "good" : v === "drop" ? "bad" : "warn"}`}>{v === "keep" ? "Keep" : v === "drop" ? "Drop" : "Unsure"}</span><b>{n(sm[v] ?? 0)}</b><span className="tiny dim">{Math.round(((sm[v] ?? 0) / (sm.done || 1)) * 100)}%</span></span>
              {(sm.examples?.[v] ?? []).map((e, i) => <span key={i} className="tiny ob-ex" title={`${e.reason}${e.p !== undefined ? ` · ${e.p}` : ""}`}>{e.name}</span>)}
            </div>)}
          </div>}
          {sm?.ran && !sm.running && !sm.stale && !!sm.done && rest && <div className="row" style={{ gap: 10, flexWrap: "wrap", alignItems: "center" }}>
            {rest.running ? <span className="small dim">Scoring the rest… {n(rest.done)} of {n(rest.total)}</span>
              : rest.left ? <><span className="small dim">{(sm.keep ?? 0) / (sm.done || 1) < 0.4 ? "Under 40% kept: tighten the criteria or the source before scoring the rest." : "Looks right? Score the rest."}</span><span className="grow" /><button className="btn" disabled={!!busy || edited} onClick={() => act("rest", { action: "rest" })}>{busy === "rest" ? "Starting…" : `Score the rest · ${n(rest.left)} rows · ${cr(rest.credits)}`}</button></>
              : <span className="small">All {n(rest.total)} scored: <b>{n(rest.keep)}</b> keep · {n(rest.unsure)} unsure · {n(rest.drop)} drop</span>}
          </div>}
        </>}
      </div>

      {/* 5. Facts */}
      <div className="card col pl-step" style={{ gap: 10 }}>
        <div className="row pl-stephead"><span className="tiny dim ob-k">Facts</span><span className="grow" />
          {steps.facts && <button className="btn small ghost" disabled={!!busy} onClick={() => act("ideas", { action: "suggest_facts" })}>{busy === "ideas" ? "Thinking…" : "Suggest others"}</button>}</div>
        {!steps.facts ? <div className="row" style={{ gap: 10, flexWrap: "wrap" }}><span className="small">Facts you can see on their site or listing make each segment's email specific.</span><span className="grow" />
          <button className="btn" disabled={!!busy} onClick={() => act("ideas", { action: "suggest_facts" })}>{busy === "ideas" ? "Thinking…" : "Suggest facts"}</button></div>
          : steps.facts.map((f) => <div key={f.id} className="row ob-fact">
            <span className="col grow" style={{ gap: 2, minWidth: 0 }}><b className="small" title={f.question}>{f.name}</b><span className="tiny dim">{f.kind === "yesno" ? "Yes / No" : f.kind === "band" ? "1 · 2–5 · 6+" : "Latest job post"}</span></span>
            {f.key ? <span className="small dim">{f.running ? `Adding… ${n(f.done ?? 0)} of ${n(f.rows)}` : f.kind === "hiring" ? `${n(f.filled ?? 0)} hiring` : `${n(f.filled ?? 0)} answered`}</span>
              : <button className="btn small" disabled={!!busy || !f.rows} title={`On ${n(f.rows)} rows${fit?.rest?.drop ? " (dropped rows left out)" : ""}`} onClick={() => act(f.id, { action: "add_fact", fact: f.id })}>{busy === f.id ? "Adding…" : `Add · ${cr(f.credits)}`}</button>}
          </div>)}
      </div>

      {/* 6. Segments */}
      <div className="card ob-next pl-step" style={{ marginTop: 0 }}>
        <span className="tiny dim ob-k">Segments</span><span className="small dim">Slices of 2–10k by where they&apos;re listed and the facts above, each with its own angle.</span><span className="grow" />
        <Link className="btn" href={`/outbound/t/${tableId}?segments=1`}>Split into segments</Link>
      </div>

      {/* 7. People */}
      {p && <div className="card col pl-step" style={{ gap: 10 }}>
        <div className="row pl-stephead"><span className="tiny dim ob-k">People</span><span className="grow" />{p.ran && !p.running ? <span className="tag good">Done</span> : null}</div>
        {p.site > 0 && <div className="pl-report small">{Math.round(p.off_pct * 100)}% aren&apos;t on LinkedIn: built from their sites</div>}
        <div className="row" style={{ gap: 14, flexWrap: "wrap", alignItems: "center" }}>
          <span className="small" title="Decision maker, then the work email waterfall"><b>{n(p.linkedin)}</b> via LinkedIn</span>
          <span className="small" title="Names from their own team or about page, an address built from the name, checked three ways: syntax, mail server, verifier"><b>{n(p.site)}</b> from their site</span>
          {p.no_domain > 0 && <span className="small dim" title="Find their websites first">{n(p.no_domain)} without a website</span>}
          <label className="row small" style={{ gap: 6 }} title="When no name works, use their generic inbox (info@). Those rows get the no-greeting email."><input type="checkbox" checked={generic} onChange={(e) => setGeneric(e.target.checked)} />info@ when no name{p.generic_default ? " · on for local" : ""}</label>
          <span className="grow" />
          {(!p.ran || generic !== p.generic) && <button className="btn primary" disabled={!!busy || !p.rows} onClick={() => act("people", { action: "people", generic })}>{busy === "people" ? "Starting…" : `Find the people · ${cr(p.credits)}`}</button>}
        </div>
        {p.ran && <span className="small">{p.running ? <span className="dim">Finding people… </span> : null}<b>{n(p.from_linkedin ?? 0)}</b> via LinkedIn · <b>{n(p.from_site ?? 0)}</b> from their sites · <b>{n(p.generic_found ?? 0)}</b> info@ <span className="dim">(no greeting)</span>{!p.running ? <> · {n(p.none ?? 0)} none</> : null}</span>}
        {p.ran && !p.running && <div className="row" style={{ gap: 8 }}><span className="grow" /><Link className="btn" href={`/outbound/t/${tableId}`}>Open the list</Link></div>}
      </div>}
      {err && <ErrorLine>{err}</ErrorLine>}
    </div>
  );
}
