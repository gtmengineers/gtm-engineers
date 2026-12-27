"use client";
// Proposed segments: slices of this table by facts you can see (job title, company size, industry, signal),
// each with its count and an angle. Nothing is ticked: the person picks the groups to write for. Saving makes saved views
// and asks their Claude for one message per group.
import { useEffect, useState } from "react";
import { Modal } from "@/components/shell";
import { post } from "@/components/outbound-agent";

type Seg = { id: string; name: string; label: string; filters: { col: string; op: string; value?: string }[]; count: number; share: number; angle: string };

export function SegmentsModal({ tableId, onClose, onSaved, noun = "rows" }: { tableId: string; onClose: () => void; onSaved: (first: Seg | null, chosen: Seg[]) => void; noun?: string }) {
  const [d, setD] = useState<{ total: number; segments: Seg[] } | null>(null);
  const [pick, setPick] = useState<string[]>([]);
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  useEffect(() => { post("/api/outbound/segments", { action: "propose", table_id: tableId }).then(({ ok, j }) => { if (!ok) return setErr(j.error); setD(j); setPick([]); }); }, [tableId]);
  async function save() {
    setBusy(true);
    const chosen = d!.segments.filter((s) => pick.includes(s.id));
    const { ok, j } = await post("/api/outbound/segments", { action: "save", table_id: tableId, segments: chosen.map((s) => ({ name: s.name, filters: s.filters })) });
    setBusy(false);
    if (!ok) return setErr(j.error);
    onSaved(chosen[0] ?? null, chosen);
  }
  const tog = (id: string) => setPick((p) => (p.includes(id) ? p.filter((x) => x !== id) : [...p, id]));
  return (
    <Modal onClose={onClose} wide>
      <h2 style={{ margin: 0 }}>Segments</h2>
      <div className="small dim">{d ? `${d.total.toLocaleString("en-US")} ${noun}, grouped by ${[...new Set(d.segments.map((x) => x.label.toLowerCase()))].slice(0, 4).join(", ").replace(/, ([^,]*)$/, " and $1") || "what they share"}. Pick the groups to write for.` : "Reading the table…"}</div>
      {err && <div className="small" style={{ color: "var(--bad)" }}>{err}</div>}
      {d && !d.segments.length && <div className="pl-report small">Nothing to group by yet. Add a job title, company size, industry or signal column first.</div>}
      {d && d.segments.length > 0 && <div className="ob-segs">
        {d.segments.map((s) => (
          <label key={s.id} className={`ob-seg ${pick.includes(s.id) ? "on" : ""}`}>
            <input type="checkbox" checked={pick.includes(s.id)} onChange={() => tog(s.id)} />
            <span className="col" style={{ gap: 2, minWidth: 0 }}>
              <span className="row" style={{ gap: 8, flexWrap: "wrap", alignItems: "baseline" }}><b>{s.name}</b><span className="tiny dim">{s.label}</span></span>
              <span className="small dim">{s.angle}</span>
            </span>
            <span className="num small" title={`${Math.round(s.share * 100)}% of rows`}>{s.count.toLocaleString("en-US")}</span>
          </label>
        ))}
      </div>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !pick.length} onClick={save}>{busy ? "Saving…" : "Write a message per group"}</button></div>
    </Modal>
  );
}
