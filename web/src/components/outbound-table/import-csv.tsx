"use client";
import { useEffect, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { readSpreadsheet } from "@/lib/csv";
import { Modal } from "@/components/shell";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { toast } from "./toasts";
import { STANDARD, guessMapping, mapRows, type Field } from "@/lib/import-map";

/** Import a CSV or Excel file: a preview of the first rows, untick the columns you don't want, pick where each goes
 *  (guessed: Company Name → Company, Website → Domain, Email Address → Email), name the table, import. */
export function ImportCsv({ quiet, into, onDone }: { quiet?: boolean; into?: string; onDone?: (n: number) => void } = {}) {
  // A drop zone, Header rows, All / None, "2 of 3 columns selected", Change file, ⌘↵.
  const router = useRouter();
  const ref = useRef<HTMLInputElement>(null);
  const [open, setOpen] = useState(false); const [over, setOver] = useState(false);
  const [raw, setRaw] = useState<{ name: string; rows: string[][] } | null>(null);
  const [headerRow, setHeaderRow] = useState(true);
  const [keep, setKeep] = useState<boolean[]>([]); const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  // The table's own columns (importing into one), then the standard fields it doesn't have yet.
  const [existing, setExisting] = useState<Field[]>([]);
  useEffect(() => { if (!into || !open) return; fetch(`/api/outbound/tables/${into}?offset=0&limit=1`, { cache: "no-store" }).then((r) => r.json()).then((j) => setExisting((j.columns ?? []).filter((c: any) => c.kind === "input").map((c: any) => ({ key: c.key, name: c.name })))).catch(() => {}); }, [into, open]);
  const targets = useMemo(() => [...existing, ...STANDARD.filter((f) => !existing.some((c) => c.key === f.key))], [existing]);
  const [to, setTo] = useState<string[]>([]);
  const file = useMemo(() => { if (!raw) return null; const w = Math.max(...raw.rows.map((r) => r.length)); const header = headerRow ? Array.from({ length: w }, (_, i) => String(raw.rows[0]?.[i] ?? "").trim() || `Column ${i + 1}`) : Array.from({ length: w }, (_, i) => `Column ${i + 1}`); return { name: raw.name, header, lines: headerRow ? raw.rows.slice(1) : raw.rows }; }, [raw, headerRow]);
  async function pick(f: File) {
    setErr(null);
    if (!/\.(csv|xlsx)$/i.test(f.name)) return setErr("Only .csv and .xlsx files are accepted.");
    try {
      const rows = (await readSpreadsheet(f)).filter((r) => r.some((x) => String(x).trim())).map((r) => r.map((x) => String(x ?? "")));
      if (rows.length < 2) throw new Error("The file has no rows");
      setRaw({ name: f.name, rows }); setKeep(Array.from({ length: Math.max(...rows.map((r) => r.length)) }, () => true)); setName(f.name.replace(/\.(csv|xlsx)$/i, "")); setOpen(true);
    } catch (e) { setErr((e as Error).message); }
  }
  async function go() {
    if (!file || busy) return; setBusy(true); setErr(null);
    const rows = mapRows(file.header, file.lines, to, keep);
    toast("Importing CSV…", "info");
    if (into) {
      const { ok, j } = await post("/api/outbound/tableops", { action: "add_rows", table_id: into, rows });
      setBusy(false); if (!ok) return setErr(j.error);
      toast("CSV import finished"); setRaw(null); setOpen(false); onDone?.(j.added); return;
    }
    const { ok, j } = await post("/api/outbound/import", { name: name.trim() || file.name, rows });
    if (!ok) { setBusy(false); return setErr(j.error); }
    toast("CSV import finished");
    router.push(`/outbound/t/${j.table_id}?imported=${rows.length}`);
  }
  useEffect(() => { if (!open || !file) return; const k = (e: KeyboardEvent) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); go(); } }; addEventListener("keydown", k); return () => removeEventListener("keydown", k); }); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (file) setTo(guessMapping(file.header, existing)); }, [file, existing]);
  const n = keep.filter(Boolean).length;
  const close = () => { setOpen(false); setRaw(null); setErr(null); };
  return (
    <>
      <input ref={ref} type="file" accept=".csv,text/csv,.xlsx,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) pick(f); }} />
      <button className={quiet ? "linkbtn" : "btn"} onClick={() => { setErr(null); setOpen(true); }}>{into ? "Import a CSV or Excel file into this table" : "Import CSV or Excel"}</button>
      {open && <Modal wide onClose={close}>
        <div className="spread"><h2 style={{ margin: 0 }}>{file ? `Import ${file.lines.length.toLocaleString("en-US")} rows` : "Import CSV"}</h2><button className="btn ghost small" aria-label="Close" onClick={close}><Icon name="x" size={14} /></button></div>
        {!file ? <>
          <div className={`tb-drop ${over ? "over" : ""}`} role="button" tabIndex={0} onClick={() => ref.current?.click()} onKeyDown={(e) => { if (e.key === "Enter") ref.current?.click(); }}
            onDragOver={(e) => { e.preventDefault(); setOver(true); }} onDragLeave={() => setOver(false)} onDrop={(e) => { e.preventDefault(); setOver(false); const f = e.dataTransfer.files?.[0]; if (f) pick(f); }}>
            <Icon name="file" size={22} /><span>Drag &amp; drop a CSV or XLSX file here, or click to select a file.</span><kbd className="tb-kbd">Enter</kbd></div>
          <span className="tiny dim">Only .csv and .xlsx files are accepted.</span>
          {err && <span className="small" role="alert" style={{ color: "var(--er)" }}>{err}</span>}
        </> : <>
          <div className="spread small"><span className="row" style={{ gap: 10 }}><span className="dim ob-ellip" style={{ maxWidth: 260 }}><Icon name="file" size={13} /> {file.name}</span><button className="linkbtn small" onClick={() => ref.current?.click()}>Change file</button></span>
            <label className="row" style={{ gap: 6 }}><input type="checkbox" checked={headerRow} onChange={(e) => setHeaderRow(e.target.checked)} />Header rows</label></div>
          <div className="spread small"><span className="row" style={{ gap: 8 }}><button className="linkbtn small" onClick={() => setKeep(keep.map(() => true))}>✓ All</button><button className="linkbtn small" onClick={() => setKeep(keep.map(() => false))}>— None</button></span><span className="dim">{n} of {keep.length} columns selected</span></div>
          <div className="tb-impwrap"><table className="tb-list tb-imp"><thead><tr>{file.header.map((h, i) => <th key={i}><label className="row" style={{ gap: 6, flexWrap: "nowrap" }}><input type="checkbox" checked={!!keep[i]} onChange={(e) => setKeep(keep.map((k, x) => (x === i ? e.target.checked : k)))} /><span className={keep[i] ? "" : "dim"}>{h}</span></label>
              <select className="input ob-select tiny" aria-label={`${h} goes to`} title="Goes to" disabled={!keep[i]} style={{ marginTop: 4, width: "100%", padding: "2px 6px" }} value={to[i] ?? ""} onChange={(e) => { const v = e.target.value; setTo(to.map((t, x) => (x === i ? v : v && t === v ? "" : t))); }}>
                <option value="">New column</option>{targets.map((f) => <option key={f.key} value={f.key}>{f.name}</option>)}</select></th>)}</tr></thead>
            <tbody>{file.lines.slice(0, 3).map((l, r) => <tr key={r}>{file.header.map((_, i) => <td key={i} className={keep[i] ? "" : "dim"}>{l[i] ?? ""}</td>)}</tr>)}</tbody></table></div>
          {into ? <span className="small dim">Each column fills the one picked under it; &quot;New column&quot; adds it. The table&apos;s skip-duplicates rule applies.</span>
            : <label className="col small" style={{ gap: 4 }}><b>Table name</b><input className="input" value={name} onChange={(e) => setName(e.target.value)} /></label>}
          {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={close}>Cancel</button><button className="btn primary" disabled={busy || !n} onClick={go}>{busy ? "Importing…" : <>Continue <kbd className="tb-kbd">⌘↵</kbd></>}</button></div>
        </>}
      </Modal>}
    </>
  );
}
