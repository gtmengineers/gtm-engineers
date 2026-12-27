"use client";
import { adaptivePoll } from "@/lib/poll";
import { Icon } from "@/components/icons";
// Run history and Table settings, from the table's ⋯ menu.
import { useEffect, useState } from "react";
import { Modal } from "@/components/shell";
import { post } from "@/components/outbound-agent";
import { cents } from "@/lib/money";

type Run = { id: string; status: string; total: number; done: number; at: string; finished_at: string | null; columns: string[]; by: string; credits: number };
const at = (s: string) => new Date(s).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });
const took = (a: string, b: string | null) => { if (!b) return ""; const s = Math.max(1, Math.round((Date.parse(b) - Date.parse(a)) / 1000)); return s < 60 ? `${s}s` : s < 3600 ? `${Math.round(s / 60)} min` : `${Math.round(s / 3600)} h`; };
const STATUS: Record<string, [string, string]> = { running: ["Running", "acc"], done: ["Done", "good"], cancelled: ["Stopped", ""], paused: ["Paused", "warn"], failed: ["Failed", "bad"] };

export function RunHistoryModal({ tableId, onClose, onStopped }: { tableId: string; onClose: () => void; onStopped: () => void }) {
  const [runs, setRuns] = useState<Run[] | null>(null); const [err, setErr] = useState<string | null>(null);
  const load = () => post("/api/outbound/tableops", { action: "runs", table_id: tableId }).then(({ ok, j }) => { if (ok) setRuns(j.runs); else setErr(j.error); return ok ? j.runs : undefined; });
  // Polls fast while a run is going (or the list changes), else eases off to a minute.
  useEffect(() => { let busy = true; const f = () => load().then((r: Run[] | undefined) => { busy = !!r?.some((x) => x.status === "running"); return r; }); void f(); return adaptivePoll(f, { fast: 4000, busy: () => busy }).stop; }, [tableId]); // eslint-disable-line react-hooks/exhaustive-deps
  async function stop() { await post("/api/outbound/runs", { table_id: tableId }, "DELETE"); onStopped(); load(); }
  return (
    <Modal onClose={onClose} wide>
      <div className="spread"><h2 style={{ margin: 0 }}>Run history</h2>{runs?.some((r) => r.status === "running") && <button className="btn small danger" onClick={stop}>Stop all runs</button>}</div>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      {!runs ? <span className="small dim">Loading…</span> : !runs.length ? <span className="small dim">Nothing has run in this table yet.</span> : (
        <div className="tcard" style={{ maxHeight: "60vh", overflow: "auto" }}><table className="dt ah"><thead><tr><th>Started</th><th>Columns</th><th>By</th><th className="num">Rows</th><th>Status</th><th className="num">Cost</th></tr></thead>
          <tbody>{runs.map((r) => { const [l, tone] = STATUS[r.status] ?? [r.status, ""]; return (
            <tr key={r.id}><td className="sub">{at(r.at)}{r.finished_at ? <span className="dim"> · {took(r.at, r.finished_at)}</span> : null}</td>
              <td title={r.columns.join(", ")}>{r.columns.slice(0, 3).join(", ")}{r.columns.length > 3 ? ` +${r.columns.length - 3}` : ""}</td>
              <td className="sub">{r.by}</td><td className="num">{r.done.toLocaleString("en-US")}/{r.total.toLocaleString("en-US")}</td>
              <td><span className={`tag ${tone}`}>{l}</span></td><td className="num">{r.credits ? cents(r.credits) : <span className="dim">$0</span>}</td></tr>); })}</tbody></table></div>)}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Close</button></div>
    </Modal>
  );
}

type Settings = { name: string; description: string; auto_run: boolean; dedupe_key: string; workbook: string };
export function TableSettingsModal({ tableId, cols, onClose, onSaved, onSchedule }: { tableId: string; cols: { key: string; name: string }[]; onClose: () => void; onSaved: () => void; onSchedule: () => void }) {
  const [s, setS] = useState<Settings | null>(null); const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  useEffect(() => { post("/api/outbound/tableops", { action: "settings", table_id: tableId }).then(({ ok, j }) => (ok ? setS(j) : setErr(j.error))); }, [tableId]);
  async function save() {
    if (!s) return; setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/tableops", { action: "settings", table_id: tableId, save: s });
    setBusy(false); if (!ok) return setErr(j.error);
    onSaved(); onClose();
  }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Table settings</h2>
      {!s ? <span className="small dim">{err ?? "Loading…"}</span> : <div className="col" style={{ gap: 12 }}>
        <label className="col small" style={{ gap: 4 }}><span className="dim">Name</span><input className="input" value={s.name} onChange={(e) => setS({ ...s, name: e.target.value })} /></label>
        <label className="col small" style={{ gap: 4 }}><span className="dim">Description</span><textarea className="input" rows={2} placeholder="What this table is for" value={s.description} onChange={(e) => setS({ ...s, description: e.target.value })} /></label>
        <label className="col small" style={{ gap: 4 }}><span className="dim">Folder</span><input className="input" placeholder="None" value={s.workbook} onChange={(e) => setS({ ...s, workbook: e.target.value })} /></label>
        {/* Table settings sections: Run settings, Scheduled column reruns, Deduplication. */}
        <details className="wf-sec" open><summary>Run settings</summary><div className="col" style={{ gap: 6, paddingTop: 6 }}>
          <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={s.auto_run} onChange={() => setS({ ...s, auto_run: !s.auto_run })} />Auto-run</label>
          <span className="tiny dim">{s.auto_run ? "On: new rows run every column by themselves." : "Off: new rows wait until you click Run."}</span></div></details>
        <details className="wf-sec"><summary>Refresh on a schedule</summary><div className="col" style={{ gap: 6, paddingTop: 6 }}>
          <span className="tiny dim">Re-run columns daily, weekly or monthly, at a time you pick.</span>
          <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => { onClose(); onSchedule(); }}><Icon name="clock" size={13} />Manage schedules</button></div></details>
        <details className="wf-sec" open={!!s.dedupe_key}><summary>Remove duplicates</summary><div className="col" style={{ gap: 6, paddingTop: 6 }}>
          <label className="spread small" style={{ gap: 8 }}><span className="dim">Skip new rows already in the table, matched on</span>
            <select className="input ob-select" style={{ width: "auto", maxWidth: 220 }} value={s.dedupe_key} onChange={(e) => setS({ ...s, dedupe_key: e.target.value })}><option value="">Don&apos;t skip</option>{cols.map((c) => <option key={c.key} value={c.key}>{c.name}</option>)}</select></label></div></details>
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
        <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !s.name.trim()} onClick={save}>{busy ? "Saving…" : "Save settings"}</button></div>
      </div>}
    </Modal>
  );
}
