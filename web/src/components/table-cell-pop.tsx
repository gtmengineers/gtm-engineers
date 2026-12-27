"use client";
// The cell popover: click a cell and its fields open beside it, searchable, each one
// "Add as column" in a click; who found it and the credits it used; Re-run this cell; Lock cell (runs skip it); earlier
// values and comments. Esc closes.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { RowComments } from "@/components/outbound-tabletools";
import { cents } from "@/lib/money";

type Cell = { status: string; display: string; data: any; error: string | null };
type Col = { key: string; name: string; kind: string; run_condition: string | null; config?: any };
type Info = { history: { display: string; replaced_at: string }[]; cell: { credits: number; found_by: string | null; locked: boolean; at: string } | null };

const HIDE = new Set(["tried", "max_cost_usd", "provider", "source", "cost", "credits", "raw", "chain", "citations", "_was", "_changed", "edited"]);
const nice = (k: string) => k.replace(/[._]/g, " ").replace(/\s+/g, " ").trim().replace(/^./, (c) => c.toUpperCase());

/** A cell's value as fields: top-level values, and one level into records (company › industry). */
const glyph = (v: string) => (/^-?[\d,.]+%?$/.test(v) ? "hash" : /^https?:\/\//.test(v) ? "link" : /@.+\./.test(v) ? "at" : /^\d{4}-\d{2}-\d{2}/.test(v) ? "calendar" : v === "Yes" || v === "No" ? "check" : "type");
export function fieldsOf(data: any): { path: string; label: string; value: string }[] {
  if (data === null || data === undefined) return [];
  if (typeof data !== "object") return [];
  const out: { path: string; label: string; value: string }[] = [];
  for (const [k, v] of Object.entries(data)) {
    if (HIDE.has(k) || k.startsWith("_") || v === null || v === undefined || v === "") continue;
    if (Array.isArray(v)) { if (v.length && v.every((x) => typeof x !== "object")) out.push({ path: k, label: nice(k), value: v.join(", ") }); continue; }
    if (typeof v === "object") { for (const [k2, v2] of Object.entries(v as any)) if (v2 !== null && v2 !== "" && typeof v2 !== "object") out.push({ path: `${k}.${k2}`, label: `${nice(k)} › ${nice(k2)}`, value: typeof v2 === "boolean" ? (v2 ? "Yes" : "No") : String(v2) }); continue; }
    out.push({ path: k, label: nice(k), value: typeof v === "boolean" ? (v ? "Yes" : "No") : String(v) });
  }
  return out;
}

export function CellPop({ tableId, rowId, col, cell, anchor, onClose, onChanged, onRun, onEdited }: {
  tableId: string; rowId: string; col: Col; cell?: Cell; anchor: DOMRect; onClose: () => void; onChanged: (msg?: string) => void; onRun: () => void; onEdited?: (was: any, now: any) => void;
}) {
  const [info, setInfo] = useState<Info | null>(null);
  const [q, setQ] = useState("");
  const [added, setAdded] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [wide, setWide] = useState<Set<string>>(new Set()); const [copied, setCopied] = useState<string | null>(null);
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState<{ left: number; top: number; maxH: number }>({ left: anchor.left, top: anchor.bottom + 4, maxH: 480 });
  useEffect(() => { fetch(`/api/outbound/tableops?table_id=${tableId}&row=${rowId}&col=${col.key}`, { cache: "no-store" }).then((r) => r.json()).then(setInfo).catch(() => {}); }, [tableId, rowId, col.key, cell?.status, cell?.display]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    const click = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node) && !(e.target as HTMLElement).closest?.(".pl-cell")) onClose(); };
    addEventListener("keydown", key); addEventListener("mousedown", click);
    return () => { removeEventListener("keydown", key); removeEventListener("mousedown", click); };
  }, [onClose]);
  // Beside the cell: below it if there's room, otherwise above; kept inside the window.
  useLayoutEffect(() => {
    const W = 440, vw = window.innerWidth, vh = window.innerHeight;
    const left = Math.max(8, Math.min(anchor.left, vw - W - 8));
    const below = vh - anchor.bottom - 12, above = anchor.top - 12;
    const h = ref.current?.offsetHeight ?? 360;
    if (below >= Math.min(h, 360) || below >= above) setPos({ left, top: anchor.bottom + 4, maxH: below });
    else setPos({ left, top: Math.max(8, anchor.top - 4 - Math.min(h, above)), maxH: above });
  }, [anchor.left, anchor.top, anchor.bottom, info]);

  const fields = useMemo(() => fieldsOf(cell?.data), [cell?.data]);
  const shown = fields.filter((f) => !q.trim() || `${f.label} ${f.value}`.toLowerCase().includes(q.trim().toLowerCase()));
  const cites: { url: string; title?: string }[] = Array.isArray(cell?.data?.citations) ? cell!.data.citations : [];
  const why = cell?.data?.reason ?? cell?.data?.why ?? null;
  const trace: any = cell?.data?._trace ?? null;
  const input = col.kind === "input";
  const locked = !!info?.cell?.locked;
  // Columns you fill by hand (and imported ones) are typed into here.
  const type: string = col.config?.type ?? "text";
  const [draft, setDraft] = useState<string>(cell?.status === "done" ? String(cell.data ?? cell.display ?? "") : "");
  const [saveErr, setSaveErr] = useState<string | null>(null);
  // Type over a found or written value: saved as edited and the cell locked so runs keep it.
  const [editing, setEditing] = useState(false); const [over, setOver] = useState(String(cell?.data?.text ?? cell?.display ?? ""));
  async function setValue(v: any) {
    setSaveErr(null);
    const was = cell?.status === "done" ? (cell.data?.text ?? cell.data ?? cell.display) : "";
    const { ok, j } = await post("/api/outbound/tableops", { action: "set_cell", table_id: tableId, row_id: rowId, col: col.key, value: v });
    if (!ok) return setSaveErr(j.error);
    onEdited?.(was, v); onChanged();
  }

  async function addColumn(f: { path: string; label: string }) {
    setBusy(f.path);
    const { ok, j } = await post("/api/outbound/columns", { action: "add", table_id: tableId, item: "formula", text: `{{${col.key}.${f.path}}}`, name: f.label.split(" › ").pop(), run: "all" });
    if (ok && j.key) await post("/api/outbound/tableops", { action: "move_column_after", table_id: tableId, key: j.key, after: col.key });
    setBusy(null);
    if (!ok) return onChanged(j.error);
    setAdded((s) => new Set(s).add(f.path)); onChanged();
  }
  async function lock(on: boolean) {
    setInfo((i) => (i ? { ...i, cell: { ...(i.cell ?? { credits: 0, found_by: null, at: "" }), locked: on } } : i));
    await post("/api/outbound/tableops", { action: "lock", table_id: tableId, row_id: rowId, col: col.key, locked: on });
  }
  const status = input ? null : !cell || cell.status === "empty" ? "Not run yet" : cell.status === "no_result" ? "Nothing found" : cell.status === "error" ? "Error" : cell.status === "skipped" ? "Skipped by its condition" : cell.status === "queued" ? "Queued" : cell.status === "running" ? "Running" : cell.status === "on_hold" ? "On hold" : null;

  return (
    <div ref={ref} className="tb-pop" role="dialog" aria-label={`${col.name} cell`} style={{ left: pos.left, top: pos.top, maxHeight: Math.max(220, pos.maxH) }}>
      <div className="tb-pop-head">
        <b>{col.name}</b>
        {status ? <span className={`tag ${cell?.status === "error" ? "bad" : ""}`}>{status}</span> : null}
        <span className="grow" />
        <button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button>
      </div>
      {fields.length > 6 && <div className="tb-pop-search"><Icon name="search" size={14} /><input autoFocus placeholder="Search fields" value={q} onChange={(e) => setQ(e.target.value)} /></div>}
      <div className="tb-pop-body">
        {input && <div className="tb-edit">
          {type === "multiselect" ? <div className="ob-dedupe">{(col.config?.options ?? []).map((o: string) => { const cur: string[] = Array.isArray(cell?.data) ? cell!.data : []; const on = cur.includes(o); return <label key={o} className="row small" style={{ gap: 6 }}><input type="checkbox" checked={on} onChange={() => setValue(on ? cur.filter((x) => x !== o) : [...cur, o])} />{o}</label>; })}</div>
            : type === "file" ? <label className="col small" style={{ gap: 6 }}>{cell?.data?.key && <a href={`/api/outbound/cellfile?k=${encodeURIComponent(cell.data.key)}`} target="_blank" rel="noreferrer">{cell.data.name ?? "File"}</a>}
                <input type="file" accept=".pdf,image/png,image/jpeg,image/webp" onChange={async (e) => { const f = e.target.files?.[0]; if (!f) return; setSaveErr(null); const fd = new FormData(); fd.set("table_id", tableId); fd.set("row_id", rowId); fd.set("col", col.key); fd.set("file", f); const r = await fetch("/api/outbound/cellfile", { method: "POST", body: fd }); const j = await r.json().catch(() => ({})); if (!r.ok) return setSaveErr(j.error ?? "Couldn't upload"); onChanged(); }} />
                <span className="tiny dim">PDF or picture, up to 10 MB</span></label>
            : type === "richtext" ? <textarea className="input" rows={6} autoFocus placeholder="Type a value" value={draft} onChange={(e) => setDraft(e.target.value)} onBlur={() => draft !== (cell?.status === "done" ? String(cell.data ?? cell.display ?? "") : "") && setValue(draft)} onKeyDown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) { e.preventDefault(); setValue(draft).then(onClose); } }} />
            : type === "checkbox" ? <label className="row small" style={{ gap: 8 }}><input type="checkbox" autoFocus defaultChecked={!!cell?.data} onChange={(e) => setValue(e.target.checked)} />{col.name}</label>
            : type === "select" ? <select className="input" autoFocus defaultValue={cell?.status === "done" ? String(cell.data ?? "") : ""} onChange={(e) => setValue(e.target.value)}><option value="">Pick one</option>{(col.config?.options ?? []).map((o: string) => <option key={o} value={o}>{o}</option>)}</select>
            : <input className="input" autoFocus type={type === "number" ? "number" : type === "date" ? "date" : type === "url" || type === "image" ? "url" : "text"} placeholder={type === "url" || type === "image" ? "https://" : "Type a value"} value={draft}
                onChange={(e) => setDraft(e.target.value)} onBlur={() => draft !== (cell?.status === "done" ? String(cell.data ?? cell.display ?? "") : "") && setValue(draft)}
                onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); setValue(draft).then(onClose); } }} />}
          {saveErr ? <span className="tiny" style={{ color: "var(--er)" }}>{saveErr}</span> : !["checkbox", "select", "multiselect", "file"].includes(type) && <span className="tiny dim">{type === "richtext" ? "⌘ Enter saves · Enter for a new line" : "Enter saves"}</span>}
        </div>}
        {cell?.status === "error" && cell.error && <div className="small" style={{ color: "var(--er)" }}>{cell.error}</div>}
        {!input && editing ? <div className="tb-edit"><textarea className="input" rows={4} autoFocus value={over} onChange={(e) => setOver(e.target.value)} onKeyDown={async (e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); await setValue(over); setEditing(false); } else if (e.key === "Escape") { e.stopPropagation(); setEditing(false); } }} />
            <div className="row" style={{ gap: 6 }}><button className="btn primary small" onClick={async () => { await setValue(over); setEditing(false); }}>Save</button><button className="btn ghost small" onClick={() => setEditing(false)}>Cancel</button><span className="tiny dim">Esc to cancel · Enter to save · ⇧+Enter new line</span></div></div>
          : cell?.status === "done" && !fields.length && !input && <div className="tb-pop-value">{cell.display}{cell.data?.edited && <span className="tag mute" style={{ marginLeft: 6 }}>Edited</span>}</div>}
        {why && <div className="small"><span className="dim">Why · </span>{String(why)}</div>}
        {shown.length > 0 && <div className="tb-fields">{shown.map((f) => (
          <div key={f.path} className="tb-field">
            <span className="tb-fk"><Icon name={glyph(f.value)} size={12} />{f.label}</span>
            <span className={`tb-fv ${wide.has(f.path) ? "wide" : ""}`} title={f.value}>{f.value}{f.value.length > 48 && <button className="tb-fexp" aria-label={wide.has(f.path) ? "Show less" : "Show all"} onClick={() => setWide((w) => { const n = new Set(w); if (n.has(f.path)) n.delete(f.path); else n.add(f.path); return n; })}><Icon name={wide.has(f.path) ? "down" : "chevron"} size={11} /></button>}</span>
            <button className="tb-fcopy" aria-label={`Copy ${f.label}`} title="Copy" onClick={() => { navigator.clipboard?.writeText(f.value); setCopied(f.path); setTimeout(() => setCopied(null), 1200); }}><Icon name={copied === f.path ? "check2" : "file"} size={11} /></button>
            {!input && (added.has(f.path) ? <span className="tb-fadd done"><Icon name="check2" size={12} />Added</span>
              : <button className="tb-fadd" disabled={!!busy} onClick={() => addColumn(f)}>{busy === f.path ? "Adding…" : "Add to column"}</button>)}
          </div>))}</div>}
        {fields.length > 0 && !shown.length && <div className="small dim">No field matches “{q}”.</div>}
        {trace?.steps?.length > 0 && <div className="tb-trace"><span className="tiny dim">How it got there{trace.confidence ? <> · <b className={`tb-conf ${trace.confidence}`}>{trace.confidence === "high" ? "High" : trace.confidence === "medium" ? "Medium" : "Low"} confidence</b></> : null}</span>
          {trace.steps.map((st: any, i: number) => <div key={i} className="tb-step"><span className="tb-stepn">{i + 1}</span><span className="col" style={{ gap: 0, minWidth: 0, flex: 1 }}><span>{st.step}</span>{st.detail ? <span className="tiny dim ob-ellip">{st.detail}</span> : null}</span>{st.ms ? <span className="tiny dim">{st.ms >= 1000 ? `${(st.ms / 1000).toFixed(1)}s` : `${st.ms}ms`}</span> : null}</div>)}
          {trace.confidence && trace.confidence !== "high" && <span className="tiny dim">Check the sources before you trust it.</span>}</div>}
        {cites.length > 0 && <div className="tb-cites"><span className="tiny dim">Sources</span>{cites.slice(0, 5).map((c) => <a key={c.url} href={c.url} target="_blank" rel="noreferrer">{c.title || c.url.replace(/^https?:\/\//, "").slice(0, 70)}</a>)}</div>}
        {info?.cell && (info.cell.found_by || info.cell.credits > 0) && <div className="tb-meta">
          {info.cell.found_by && <span><span className="dim">Found by</span> {info.cell.found_by}{cell?.data?.provider && !input && <button className="tb-fadd" disabled={!!busy || added.has("provider")} onClick={() => addColumn({ path: "provider", label: "Found by" })}>{added.has("provider") ? "Added" : "Add to column"}</button>}</span>}
          <span><span className="dim">Cost</span> {cents(info.cell.credits)}</span>
        </div>}
        {info?.cell?.at && <div className="tiny dim">Last updated {new Date(info.cell.at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}</div>}
        {info && info.history.length > 0 && <div className="tb-hist"><span className="tiny dim">Earlier values</span>{info.history.map((x, i) => <span key={i} className="small"><span className="dim">{new Date(x.replaced_at).toLocaleDateString("en-US", { day: "numeric", month: "short" })} · </span>{x.display}</span>)}</div>}
        <RowComments tableId={tableId} rowId={rowId} colKey={col.key} onChange={() => onChanged()} />
      </div>
      {!input && <div className="tb-pop-foot">
        <button className="btn small" disabled={locked} title={locked ? "Unlock it first" : undefined} onClick={onRun}><Icon name="play" size={12} />Re-run this cell</button>
        {cell?.status === "done" && !editing && <button className="btn ghost small" onClick={() => { setOver(String(cell?.data?.text ?? cell?.display ?? "")); setEditing(true); }}><Icon name="pen" size={12} />Edit</button>}
        <label className="row small" style={{ gap: 6 }} title="Runs skip this cell and keep its value"><input type="checkbox" checked={locked} onChange={(e) => lock(e.target.checked)} /><Icon name="lock" size={13} />Lock cell (AI won&apos;t rewrite it)</label>
        <span className="grow" />
        <span className="tiny dim"><kbd>Esc</kbd> to close</span>
      </div>}
    </div>
  );
}
