"use client";
// Schedules in the table's toolbar: a clock with how many schedules the table has; open it to set the whole table's
// schedule, and see, pause, skip, run now or edit each column's.
import { useEffect, useState } from "react";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { fmtHour, fmtWeekdayTime } from "@/lib/dates";

export type Which = "all" | "empty" | "errors";
export type Sched = { days: number; hour: number | null; tz: string; which: Which; paused?: boolean; skip_until?: string | null; last_at?: string | null; next?: string | null; cols?: string[]; dependents?: boolean };
type List = { table: Sched | null; columns: (Sched & { key: string; name: string })[]; count: number };

export const EVERY: [number, string][] = [[0, "Never"], [1, "Every day"], [7, "Every week"], [30, "Every month"], [90, "Every 3 months"]];
export const WHICH: [Which, string][] = [["all", "Every row"], ["empty", "Rows without a value"], ["errors", "Rows with an error"]];
const myTz = () => { try { return Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC"; } catch { return "UTC"; } };
export const TZS = () => [...new Set([myTz(), "UTC", "America/New_York", "America/Chicago", "America/Los_Angeles", "Europe/London", "Europe/Berlin", "Asia/Kolkata", "Asia/Singapore", "Asia/Dubai", "Australia/Sydney"])];
/** A saved schedule with no columns named re-runs all of them; in the form that's no list, and an empty list is none ticked. */
const asDraft = (s: Sched): Sched => ({ ...s, cols: s.cols?.length ? s.cols : undefined });
const hh = (h: number) => fmtHour(h);
export const when = (iso?: string | null) => (iso ? fmtWeekdayTime(iso) : "");

/** At what hour, in which time zone, and for which rows: the parts of a schedule after "how often". */
export function SchedAt({ hour, tz, which, onChange }: { hour: number | null; tz: string; which: Which; onChange: (p: Partial<Sched>) => void }) {
  return (
    <div className="row" style={{ gap: 6 }}>
      <select className="input ob-select" style={{ width: "auto" }} aria-label="At" value={hour === null ? "" : String(hour)} onChange={(e) => onChange({ hour: e.target.value === "" ? null : Number(e.target.value) })}>
        <option value="">Any time</option>{Array.from({ length: 24 }, (_, h) => <option key={h} value={h}>at {hh(h)}</option>)}
      </select>
      {hour !== null && <select className="input ob-select" style={{ width: "auto", maxWidth: 170 }} aria-label="Time zone" value={tz} onChange={(e) => onChange({ tz: e.target.value })}>{[...new Set([tz, ...TZS()])].map((z) => <option key={z} value={z}>{z.replace(/_/g, " ")}</option>)}</select>}
      <select className="input ob-select" style={{ width: "auto" }} aria-label="Which rows" value={which} onChange={(e) => onChange({ which: e.target.value as Which })}>{WHICH.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
    </div>
  );
}

export function SchedulesButton({ tableId, onEdit, onRan, refreshKey, openSignal, columns = [] }: { tableId: string; onEdit: (key: string) => void; onRan: () => void; refreshKey?: number; openSignal?: number; columns?: { key: string; name: string }[] }) {
  const [custom, setCustom] = useState(false);
  const [list, setList] = useState<List | null>(null);
  const [open, setOpen] = useState(false); const [msg, setMsg] = useState<string | null>(null); const [err, setErr] = useState<string | null>(null);
  const [draft, setDraft] = useState<Sched>({ days: 0, hour: 9, tz: myTz(), which: "all" });
  const load = () => post("/api/outbound/tableops", { action: "schedules", table_id: tableId }).then(({ ok, j }) => { if (ok) { setList(j); if (j.table) setDraft(asDraft(j.table)); } });
  useEffect(() => { load(); }, [tableId, refreshKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (openSignal) setTimeout(() => setOpen(true), 0); }, [openSignal]);
  useEffect(() => { if (!open) return; const close = () => setOpen(false); addEventListener("click", close); return () => removeEventListener("click", close); }, [open]);
  async function act(body: any, said?: string) {
    setErr(null); setMsg(null);
    const { ok, j } = await post("/api/outbound/tableops", { table_id: tableId, ...body });
    if (!ok) return setErr(j.error);
    if (j.ran !== undefined) { setMsg(`Running ${j.ran} ${j.ran === 1 ? "row" : "rows"}`); onRan(); load(); return; }
    setList(j); if (j.table) setDraft(asDraft(j.table)); if (said) setMsg(said);
  }
  const n = list?.count ?? 0;
  const t = list?.table;
  const none = draft.days > 0 && draft.cols?.length === 0;
  const skipTo = (s: Sched) => { const nx = s.next ? Date.parse(s.next) : Date.now(); return new Date(nx + 3_600_000).toISOString(); };
  const row = (s: Sched, key: string | null, name: string) => (
    <div key={key ?? "__table"} className="tb-sched">
      <div className="spread" style={{ gap: 8 }}>
        <span className="col" style={{ gap: 1, minWidth: 0 }}>
          <b className="small">{name}</b>
          <span className="tiny dim">{EVERY.find(([d]) => d === s.days)?.[1] ?? `Every ${s.days} days`}{s.hour !== null ? ` at ${hh(s.hour)} ${s.tz.replace(/_/g, " ")}` : ""} · {WHICH.find(([w]) => w === s.which)?.[1].toLowerCase()}</span>
          <span className="tiny">{s.paused ? <span className="tag">Paused</span> : s.next ? <>Next {when(s.next)}{s.skip_until ? " (one skipped)" : ""}</> : null}{s.last_at ? <span className="dim"> · last {when(s.last_at)}</span> : null}</span>
        </span>
        <span className="row" style={{ gap: 4, flexWrap: "nowrap" }}>
          <button className="btn ghost small" title="Run it now for the rows it would take" onClick={() => act({ action: "schedule_run", key })}><Icon name="play" size={12} />Run now</button>
          <button className="btn ghost small" onClick={() => act({ action: "schedule", key, patch: { paused: !s.paused } }, s.paused ? "Resumed" : "Paused")}>{s.paused ? "Resume" : "Pause"}</button>
          {!s.paused && <button className="btn ghost small" title="Skip the next run" onClick={() => act({ action: "schedule", key, patch: { skip_until: s.skip_until ? null : skipTo(s) } }, s.skip_until ? "Next run back on" : "Next run skipped")}>{s.skip_until ? "Unskip" : "Skip next"}</button>}
          {key && <button className="btn ghost small" onClick={() => { setOpen(false); onEdit(key); }}>Edit</button>}
        </span>
      </div>
    </div>
  );
  return (
    <span className="pl-more" onClick={(e) => e.stopPropagation()}>
      <button className={`tb-btn ${n ? "on" : ""}`} title={n ? `${n} ${n === 1 ? "schedule" : "schedules"}` : "Run this table on a schedule"} onClick={() => setOpen(!open)}><Icon name="clock" size={14} /><span className="tb-lbl">Schedule</span>{n ? <b className="tb-badge">{n}</b> : null}</button>
      {open && <div className="pl-menu ob-pop tb-schedpop">
        <b className="small">Whole table</b>
        <div className="col" style={{ gap: 6 }}>
          <div className="row" style={{ gap: 6 }}>
            <select className="input ob-select" style={{ width: "auto" }} aria-label="How often" value={custom || !EVERY.some(([d]) => d === draft.days) ? "custom" : draft.days} onChange={(e) => { if (e.target.value === "custom") { setCustom(true); setDraft({ ...draft, days: draft.days || 14 }); } else { setCustom(false); setDraft({ ...draft, days: Number(e.target.value) }); } }}>{EVERY.map(([v, l]) => <option key={v} value={v}>{v ? (l === "Every day" ? "Daily" : l === "Every week" ? "Weekly" : l === "Every month" ? "Monthly" : l) : "Not on a schedule"}</option>)}<option value="custom">Custom</option></select>
            {(custom || !EVERY.some(([d]) => d === draft.days)) && <span className="row small" style={{ gap: 4 }}>every<input className="input" type="number" min={1} max={365} style={{ width: 64 }} value={draft.days} onChange={(e) => setDraft({ ...draft, days: Math.max(1, Math.min(365, Number(e.target.value) || 1)) })} />days</span>}
          </div>
          {draft.days > 0 && columns.length > 0 && <details className="tb-schedcols"><summary className="small">Columns to re-run · {draft.cols ? `${draft.cols.length} of ${columns.length}` : "all"}</summary>
            <div className="ob-dedupe">{columns.map((c) => { const on = !draft.cols || draft.cols.includes(c.key); return <label key={c.key} className="row small" style={{ gap: 6 }}><input type="checkbox" checked={on} onChange={() => { const cur = draft.cols ?? columns.map((x) => x.key); const next = on ? cur.filter((k) => k !== c.key) : [...cur, c.key]; setDraft({ ...draft, cols: next.length === columns.length ? undefined : next }); }} />{c.name}</label>; })}</div>
            <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!draft.dependents} onChange={() => setDraft({ ...draft, dependents: !draft.dependents })} />Re-run dependent columns</label></details>}
          {draft.days > 0 && <span className="tiny dim">Next runs: {[0, 1, 2].map((i) => when(new Date((t?.next ? Date.parse(t.next) : (() => { const d = new Date(); if (draft.hour !== null) { d.setHours(draft.hour, 0, 0, 0); if (d.getTime() < Date.now()) d.setDate(d.getDate() + 1); } return d.getTime(); })()) + i * draft.days * 86_400_000).toISOString())).join(" · ")}</span>}
          {draft.days > 0 && <SchedAt hour={draft.hour} tz={draft.tz} which={draft.which} onChange={(p) => setDraft({ ...draft, ...p })} />}
          <div className="row" style={{ gap: 6 }}>
            {(draft.days > 0 || t) && <button className="btn small primary" disabled={none} title={none ? "Tick at least one column to re-run" : undefined} onClick={() => act(draft.days ? { action: "schedule", key: null, patch: { days: draft.days, hour: draft.hour, tz: draft.tz, which: draft.which, cols: draft.cols ?? "all", dependents: !!draft.dependents } } : { action: "schedule", key: null, clear: true }, draft.days ? "Schedule saved" : "Schedule removed")}>{draft.days ? (t ? "Save schedule" : "Set schedule") : "Remove schedule"}</button>}
            {none && <span className="tiny dim">Tick at least one column to re-run</span>}
          </div>
        </div>
        {t && row(t, null, "This table")}
        {(list?.columns.length ?? 0) > 0 && <b className="small" style={{ marginTop: 6 }}>Columns</b>}
        {list?.columns.map((c) => row(c, c.key, c.name))}
        {!list?.columns.length && <span className="tiny dim">A column gets its own schedule in its menu › When it runs.</span>}
        {msg && <span className="small" style={{ color: "var(--ok)" }}>{msg}</span>}
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      </div>}
    </span>
  );
}
