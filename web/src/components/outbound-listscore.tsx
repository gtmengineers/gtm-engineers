"use client";
// List score: a chip on every Outbound table with the five parts on hover/click and one fix for the weakest part; it
// gates Review and send under 50. The two fixes that spend show their credits on the button before anything runs.
import { useCallback, useEffect, useRef, useState } from "react";
import { post } from "@/components/outbound-agent";
import { cents } from "@/lib/money";

export type FixKind = "run_emails" | "add_fit" | "segments" | "open_add" | "plan";
export type Fix = { kind: FixKind; label: string; item?: string; href?: string; credits?: number; rows?: number };
export type Part = { id: string; label: string; score: number | null; reason: string; fix?: Fix };
export type Score = { score: number; parts: Part[]; fix: Fix | null; weakest: string | null; rows: number; plan_id: string | null };

export const tone = (s: number | null) => (s === null ? "mute" : s >= 70 ? "good" : s >= 50 ? "warn" : "bad");
export const fixLabel = (f: Fix) => (f.credits ? `${f.label} · ${cents(f.credits)}` : f.label);

/** Loads the score; `key` changes reload it (rows added, a run finished). */
export function useListScore(tableId: string, on: boolean, key: string) {
  const [s, setS] = useState<Score | null>(null);
  const load = useCallback(() => { if (!on) return; fetch(`/api/outbound/listscore?table_id=${tableId}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j && setS(j)).catch(() => {}); }, [tableId, on]);
  useEffect(() => { load(); }, [load, key]);
  return { score: s, reload: load };
}

/** Runs a fix: the two that spend go to the server; the others open the screen that does it. */
export function useFix(tableId: string, h: { segments: () => void; add: (item: string) => void; done: () => void }) {
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function run(f: Fix) {
    setErr(null);
    if (f.kind === "segments") return h.segments();
    if (f.kind === "open_add") return h.add(f.item!);
    if (f.kind === "plan") { location.href = f.href ?? "/outbound/plan"; return; }
    setBusy(true);
    const { ok, j } = await post("/api/outbound/listscore", { table_id: tableId, fix: f.kind });
    setBusy(false);
    if (!ok) return setErr(j.error);
    h.done();
  }
  return { run, busy, err };
}

export function ListScoreChip({ s, onFix, busy, err }: { s: Score; onFix: (f: Fix) => void; busy: boolean; err: string | null }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!open) return; const off = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("click", off); return () => document.removeEventListener("click", off); }, [open]);
  // Grey, never red (red reads as an error); the weakest part shows on hover, the rest on click.
  const weak = s.parts.find((p) => p.id === s.weakest);
  return (
    <span ref={ref} className="ls-wrap">
      <button className="ls-chip" aria-expanded={open} onClick={() => setOpen(!open)} title={weak ? `Weakest part: ${weak.reason.replace(/^./, (x) => x.toLowerCase())}` : "Fit, how niche, segments, emails and mode, before you send"}>List score <b>{s.score}</b></button>
      {open && <div className="ls-pop" role="dialog" aria-label="List score">
        <div className="spread"><b className="small">List score {s.score}</b><span className="tiny dim">{s.rows.toLocaleString("en-US")} rows</span></div>
        <div className="ls-parts">{s.parts.map((p) => (
          <div key={p.id} className={`ls-part ${p.id === s.weakest ? "weak" : ""}`}>
            <span className="small">{p.label}</span>
            <span className={`tag ${tone(p.score)}`}>{p.score ?? "–"}</span>
            <span className="tiny dim ls-why">{p.reason}</span>
          </div>
        ))}</div>
        {s.fix && <button className="btn small primary" disabled={busy} onClick={() => onFix(s.fix!)}>{busy ? "Starting…" : fixLabel(s.fix)}</button>}
        {err && <span className="tiny bad">{err}</span>}
      </div>}
    </span>
  );
}

/** The send step's gate: under 50, name the weakest part and offer its fix first. */
export function ListScoreGate({ s, onFix, busy }: { s: Score; onFix: (f: Fix) => void; busy: boolean }) {
  const w = s.parts.find((p) => p.id === s.weakest);
  return (
    <div className="ls-gate">
      <span className={`tag ${tone(s.score)}`}>List score {s.score}</span>
      <span className="small grow">{w ? <><b>{w.label}:</b> {w.reason}</> : "This list is weak"}</span>
      {s.fix && <button className="btn small" disabled={busy} onClick={() => onFix(s.fix!)}>{busy ? "Starting…" : `${fixLabel(s.fix)} first`}</button>}
    </div>
  );
}
