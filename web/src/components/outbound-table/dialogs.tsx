"use client";
import { useEffect, useState } from "react";
import { Modal } from "@/components/shell";
import { Icon } from "@/components/icons";
import { KIND, post } from "@/components/outbound-agent";
import type { Column, View } from "./types";
import { TYPE_ICON, MANUAL, plural, condition } from "./shared";
import { toast } from "./toasts";
import { cents } from "@/lib/money";

/** Run column: rows without a value, or every row again, each with its credits first. */
export function RunDialog({ tableId, col, onClose, onRan, inflight = 0 }: { tableId: string; col: Column; onClose: () => void; onRan: (err?: string) => void; inflight?: number }) {
  type Est = { rows: number; up: number; usual: number; free: boolean; left_out?: number };
  const [est, setEst] = useState<Record<string, Est> | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  useEffect(() => { post("/api/outbound/columns", { action: "estimate", table_id: tableId, key: col.key }).then(({ ok, j }) => ok && setEst(j)); }, [tableId, col.key]);
  const cost = (e?: Est) => (!e ? "…" : e.free || e.up === 0 ? "Free" : e.usual && e.usual < e.up ? `Usually ${cents(e.usual)}, up to ${cents(e.up)}` : `Up to ${cents(e.up)}`);
  async function go(which: "all" | "every") {
    setBusy(which);
    const { ok, j } = await post("/api/outbound/columns", { action: "run", table_id: tableId, key: col.key, which });
    if (ok) toast(j.ran ? `Running ${plural(j.ran, "row")}` : "Every row already has a result", j.ran ? "ok" : "info");
    onRan(ok ? undefined : j.error);
  }
  const e = est as (Record<string, Est> & { condition?: string | null }) | null;
  const empty = e?.all?.rows ?? 0, every = e?.every?.rows ?? 0;
  const action = col.kind === "action";
  // Plain words: what each button does, the rows that really run,
  // and the ones the column's condition leaves out.
  const leftOut = e?.every?.left_out ?? 0;
  return (
    <Modal onClose={onClose}>
      <div className="spread"><h2 style={{ margin: 0 }}>Run {col.name}</h2><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      {!!e?.condition && <div className="small dim" style={{ marginTop: 4 }}>Only runs where {condition(e.condition)}{leftOut ? ` · ${plural(leftOut, "row")} left out` : ""}.</div>}
      <div className="tb-runopts">
        <div>
          <button className="btn primary" disabled={!est || !empty || !!busy} onClick={() => go("all")}>{busy === "all" ? "Starting…" : !est ? "Fill rows without an answer" : empty ? `Fill the ${plural(empty, "row")} without an answer` : "Every row has an answer"}</button>
          <span className="tb-cost">{cost(est?.all)}</span>
          <span className="small dim">Rows it found nothing for, failed on, or hasn&apos;t run yet. Answers it already found stay.</span>
        </div>
        {!action && <div>
          <button className="btn danger" disabled={!est || !every || !!busy} onClick={() => go("every")}>{busy === "every" ? "Starting…" : `Redo all ${plural(every, "row")}${inflight ? ` (not the ${inflight} running now)` : ""}`}</button>
          <span className="tb-cost bad">{cost(est?.every)}</span>
          <span className="small dim">Replaces every answer, including ones it found. Use this after changing the column. Old answers stay in each cell&apos;s history.</span>
        </div>}
      </div>
    </Modal>
  );
}

/** New column you fill by hand (name, type, the pick-list's options) or Rename. */
export function ColumnDialog({ spec, onClose, onSave }: { spec: { mode: "new"; at: number | null; type: string } | { mode: "rename"; col: Column }; onClose: () => void; onSave: (b: { name: string; type?: string; options?: string[] }) => Promise<string | null> }) {
  const [name, setName] = useState(spec.mode === "rename" ? spec.col.name : "");
  const [type, setType] = useState(spec.mode === "new" ? spec.type : "text");
  const [opts, setOpts] = useState("");
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const options = opts.split(/\n|,/).map((x) => x.trim()).filter(Boolean);
  const ok = spec.mode === "rename" ? !!name.trim() : (type !== "select" && type !== "multiselect") || options.length > 0;
  async function go() { if (!ok) return; setBusy(true); const e = await onSave({ name: name.trim(), type, options }); setBusy(false); if (e) setErr(e); }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>{spec.mode === "rename" ? "Rename column" : "New column"}</h2>
      <form className="col" style={{ gap: 12 }} onSubmit={(e) => { e.preventDefault(); go(); }}>
        <label className="col small" style={{ gap: 4 }}><b>Name</b><input className="input" autoFocus onFocus={(e) => e.currentTarget.select()} value={name} placeholder={spec.mode === "new" ? MANUAL.find((m) => m[0] === type)?.[1] : ""} onChange={(e) => setName(e.target.value)} /></label>
        {spec.mode === "new" && <div className="col small" style={{ gap: 4 }}><b>Type</b><div className="chips">{MANUAL.map(([t, l]) => <button type="button" key={t} className={type === t ? "on" : ""} onClick={() => setType(t)}><Icon name={TYPE_ICON[t]} size={13} /> {l}</button>)}</div></div>}
        {spec.mode === "new" && (type === "select" || type === "multiselect") && <label className="col small" style={{ gap: 4 }}><b>Options</b><textarea className="input" rows={4} placeholder={"One per line"} value={opts} onChange={(e) => setOpts(e.target.value)} /></label>}
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
        <div className="row" style={{ justifyContent: "flex-end" }}><button type="button" className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!ok || busy}>{busy ? "Saving…" : spec.mode === "rename" ? "Rename column" : "Add column"}</button></div>
      </form>
    </Modal>
  );
}

/** Save as reusable AI (one AI column) or Save as step (this column and the ones it needs, or more). */
export function SaveDialog({ tableId, spec, cols, onClose, onDone }: { tableId: string; spec: { mode: "ai" | "step"; col: Column }; cols: Column[]; onClose: () => void; onDone: (msg: string) => void }) {
  const steps = cols.filter((c) => c.kind !== "input");
  const need = (k: string, out = new Set<string>()): Set<string> => { const c = cols.find((x) => x.key === k); if (!c || c.kind === "input" || out.has(k)) return out; out.add(k); c.depends_on.forEach((d) => need(d, out)); return out; };
  const [keys, setKeys] = useState<string[]>([...need(spec.col.key)]);
  const [name, setName] = useState(spec.mode === "ai" ? spec.col.name : "");
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false); const [draft, setDraft] = useState(false);
  async function go() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", spec.mode === "ai" ? { action: "from_column", table_id: tableId, key: spec.col.key, name } : { action: "save_step", table_id: tableId, keys, name, draft });
    setBusy(false); if (!ok) return setErr(j.error);
    onDone(spec.mode === "ai" ? `Saved as the agent "${name || spec.col.name}": add it to any table from Add column › Recipes` : draft ? "Saved as a draft recipe: publish it on the Recipes page when it's ready" : "Recipe saved: add it to any table from Add column › Recipes");
  }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>{spec.mode === "ai" ? "Save as agent" : "Save as recipe"}</h2>
      <span className="small dim">{spec.mode === "ai" ? "It becomes an agent: this column then uses it, and editing the agent changes every column that uses it." : "These columns are saved together as a recipe. In any table, pick it from Add column › Recipes, match what it reads, and run it as one column or as its columns. They stay linked: change one, then “Update the recipe everywhere” from its menu."}</span>
      <label className="col small" style={{ gap: 4 }}><b>Name</b><input className="input" autoFocus value={name} placeholder={spec.mode === "step" ? "Name the step" : spec.col.name} onChange={(e) => setName(e.target.value)} /></label>
      {spec.mode === "step" && <div className="col small" style={{ gap: 4 }}><b>Columns in the step</b>{steps.map((c) => <label key={c.key} className="row" style={{ gap: 8 }}><input type="checkbox" checked={keys.includes(c.key)} onChange={(e) => setKeys(e.target.checked ? [...keys, c.key] : keys.filter((k) => k !== c.key))} />{c.name}<span className="tiny dim">{KIND[c.kind]?.[2] ?? c.kind}</span></label>)}<span className="tiny dim">Columns they read that aren&apos;t in the step become what it reads, matched to a column when you use it.</span></div>}
      {spec.mode === "step" && <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={draft} onChange={(e) => setDraft(e.target.checked)} /><span>Save as a draft <span className="dim">· not offered in tables until you publish it</span></span></label>}
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || (spec.mode === "step" && !keys.length)} onClick={go}>{busy ? "Saving…" : "Save"}</button></div>
    </Modal>
  );
}

/** The real table behind a sandbox, to look at only. */
export function ReadOnlyTable({ tableId, onClose }: { tableId: string; onClose: () => void }) {
  const [v, setV] = useState<View | null>(null); const [find, setFind] = useState("");
  useEffect(() => { fetch(`/api/outbound/tables/${tableId}?offset=0&limit=500`, { cache: "no-store" }).then((r) => r.json()).then(setV).catch(() => {}); }, [tableId]);
  const f = find.trim().toLowerCase();
  const rows = (v?.rows ?? []).filter((r) => !f || Object.values(r.cells).some((c) => String(c.display ?? "").toLowerCase().includes(f)));
  return (
    <Modal wide onClose={onClose}>
      <div className="spread"><h2 style={{ margin: 0 }}>{v?.table.name ?? "The table"} <span className="dim small" style={{ fontWeight: 400 }}>· to look at</span></h2><span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search rows" placeholder="Search" value={find} onChange={(e) => setFind(e.target.value)} /></span></div>
      {!v ? <span className="small dim">Loading…</span> : <div className="tcard" style={{ maxHeight: "62vh", overflow: "auto" }}><table className="tb-list"><thead><tr><th>#</th>{v.columns.map((c) => <th key={c.key}>{c.name}</th>)}</tr></thead>
        <tbody>{rows.map((r, i) => <tr key={r.id}><td className="dim">{i + 1}</td>{v.columns.map((c) => <td key={c.key} className="ob-ellip" style={{ maxWidth: 240 }}>{r.cells[c.key]?.status === "done" ? r.cells[c.key].display : ""}</td>)}</tr>)}</tbody></table></div>}
      {v && <span className="tiny dim">{(v as any).matching > rows.length ? `The first ${rows.length.toLocaleString("en-US")} of ${Number((v as any).matching).toLocaleString("en-US")} rows` : `${rows.length.toLocaleString("en-US")} rows`}. Change things in the sandbox, then Apply changes.</span>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Close</button></div>
    </Modal>
  );
}

/** Sandbox: make a copy with a few rows, or apply its changes (what will change is shown first). */
export function SandboxDialog({ tableId, mode, onClose, onGo }: { tableId: string; mode: "make" | "apply"; onClose: () => void; onGo: (id: string) => void }) {
  const [rows, setRows] = useState(10); const [pick, setPick] = useState<"first" | "random">("first"); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const [d, setD] = useState<{ name: string; add: string[]; change: string[]; removed: string[] } | null>(null);
  useEffect(() => { if (mode === "apply") post("/api/outbound/tableops", { action: "sandbox_diff", table_id: tableId }).then(({ ok, j }) => (ok ? setD(j) : setErr(j.error))); }, [mode, tableId]);
  async function go() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/tableops", mode === "make" ? { action: "sandbox", table_id: tableId, rows, pick } : { action: "sandbox_apply", table_id: tableId });
    setBusy(false); if (!ok) return setErr(j.error); onGo(j.table_id);
  }
  const nothing = d && !d.add.length && !d.change.length;
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>{mode === "make" ? "Try changes in a sandbox" : `Apply changes to ${d?.name ?? "the table"}`}</h2>
      {mode === "make" ? <>
        <span className="small dim">A copy of this table with its first rows and their values. Add or change columns there and run them; nothing is sent from a sandbox. Then apply the changes here, or discard the copy.</span>
        <label className="spread small"><span className="dim">Rows to copy</span><select className="input ob-select" style={{ width: "auto" }} value={rows} onChange={(e) => setRows(Number(e.target.value))}>{[10, 25, 50].map((n) => <option key={n} value={n}>{n} rows</option>)}</select></label>
        <label className="spread small"><span className="dim">Which rows</span><span className="chips"><button className={pick === "first" ? "on" : ""} onClick={() => setPick("first")}>The first ones</button><button className={pick === "random" ? "on" : ""} onClick={() => setPick("random")}>A random set</button></span></label>
      </> : !d ? <span className="small dim">{err ?? "Working out what changed…"}</span> : <div className="col small" style={{ gap: 6 }}>
        {d.add.length > 0 && <span><b>Adds</b> {d.add.join(", ")}</span>}
        {d.change.length > 0 && <span><b>Changes</b> {d.change.join(", ")} <span className="dim">(their values stay and show as changed until re-run)</span></span>}
        {d.removed.length > 0 && <span className="dim">Columns you removed in the sandbox stay in the real table: {d.removed.join(", ")}.</span>}
        {nothing && <span className="dim">Nothing changed in the sandbox.</span>}
        <span className="dim">The sandbox is removed after applying.</span>
      </div>}
      {err && mode === "make" && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || (mode === "apply" && (!d || !!nothing))} onClick={go}>{busy ? "Working…" : mode === "make" ? `Open a sandbox with ${rows} rows` : "Apply changes"}</button></div>
    </Modal>
  );
}

/** Dep Graph: every column in layers by what it reads, lines from each input. */
export function DepGraph({ cols, onClose }: { cols: Column[]; onClose: () => void }) {
  const keys = new Set(cols.map((c) => c.key));
  const depth = new Map<string, number>();
  const d = (k: string, seen = new Set<string>()): number => { if (depth.has(k)) return depth.get(k)!; if (seen.has(k)) return 0; seen.add(k); const c = cols.find((x) => x.key === k); const deps = (c?.depends_on ?? []).map((x) => x.split(".")[0]).filter((x) => keys.has(x) && x !== k); const v = deps.length ? 1 + Math.max(...deps.map((x) => d(x, seen))) : 0; depth.set(k, v); return v; };
  cols.forEach((c) => d(c.key));
  const layers: Column[][] = []; cols.forEach((c) => { const l = depth.get(c.key) ?? 0; (layers[l] ??= []).push(c); });
  const W = 190, H = 34, GX = 60, GY = 12;
  const pos = new Map<string, { x: number; y: number }>(); layers.forEach((l, i) => l.forEach((c, j) => pos.set(c.key, { x: i * (W + GX), y: j * (H + GY) })));
  const width = layers.length * (W + GX), height = Math.max(...layers.map((l) => l.length)) * (H + GY);
  return (
    <Modal wide onClose={onClose}>
      <div className="spread"><h2 style={{ margin: 0 }} title="Which columns feed which">Column map</h2><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <span className="small dim">Each column and the columns it reads. Left to right in run order.</span>
      <div className="tb-dep"><svg width={width} height={height} role="img" aria-label="Column dependencies">
        {cols.flatMap((c) => (c.depends_on ?? []).map((x) => x.split(".")[0]).filter((x, i, a) => keys.has(x) && x !== c.key && a.indexOf(x) === i).map((x) => { const a = pos.get(x)!, b = pos.get(c.key)!; return <path key={`${x}-${c.key}`} d={`M${a.x + W} ${a.y + H / 2} C${a.x + W + GX / 2} ${a.y + H / 2} ${b.x - GX / 2} ${b.y + H / 2} ${b.x} ${b.y + H / 2}`} className="tb-depline" />; }))}
        {cols.map((c) => { const p = pos.get(c.key)!; const [icon] = KIND[c.kind] ?? KIND.input; return <g key={c.key} transform={`translate(${p.x},${p.y})`}><rect width={W} height={H} rx={6} className={`tb-depnode k-${c.kind}`} /><text x={10} y={H / 2 + 4} className="tb-deptext">{icon} {c.name.length > 22 ? c.name.slice(0, 21) + "…" : c.name}</text></g>; })}
      </svg></div>
    </Modal>
  );
}
