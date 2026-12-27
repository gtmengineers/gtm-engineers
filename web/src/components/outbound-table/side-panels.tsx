"use client";
import type { Dispatch, SetStateAction } from "react";
import { ReportView } from "@/components/research-report";
import { Modal } from "@/components/shell";
import { AddColumnPanel, CoveragePanel, ProvidersPanel, RunSettingsPanel } from "@/components/outbound-columns";
import { AddRowsPanel } from "@/components/table-addrows";
import { SegmentsModal } from "@/components/outbound-segments";
import { DedupeModal, EMPTY_VIEW, RowComments, type ViewSpec } from "@/components/outbound-tabletools";
import type { Cell, Column, View, Embed, ColPanelSpec } from "./types";
import { condition, angleOf } from "./shared";
import { CellView, CellFacts, CellHistory } from "./cell";
import { EnrichPanel } from "./enrich-panel";

type Set_<T> = Dispatch<SetStateAction<T>>;
/** What the side panels read from the table (kept explicit so the table's state type doesn't loop back here). */
type SidePanelsIn = {
  tableId: string; embed?: Embed; view: View | null; cols: Column[];
  sel: { row: string; col: Column } | null; setSel: Set_<{ row: string; col: Column } | null>; selCell: Cell | null | undefined;
  openPanel: (open: boolean) => void; loadCounts: () => void; loadTable: () => Promise<void>;
  run: (keys: string[], opts?: { only_missing?: boolean; row_ids?: string[] }) => Promise<void>;
  dedupe: boolean; setDedupe: Set_<boolean>; segs: boolean; setSegs: Set_<boolean>; setViewsKey: Set_<number>; setVs: Set_<ViewSpec>;
  askAI: (text: string) => void; sayAI: (text: string) => void;
  confirmDel: ConfirmDel | null; setConfirmDel: Set_<ConfirmDel | null>;
  colPanel: ColPanelSpec; setColPanel: Set_<ColPanelSpec>; openCol: (p: NonNullable<ColPanelSpec>) => void;
  setMapped: Set_<string[]>; setPreview: Set_<{ name: string; values: Record<string, string> } | null>; autoOn: boolean;
  exportCsv: (only?: Set<string>, as?: "csv" | "xlsx") => Promise<void>;
  idFilter: { label: string; ids: string[] } | null; setIdFilter: Set_<{ label: string; ids: string[] } | null>;
  enrich: string[] | null; setEnrich: Set_<string[] | null>; setChecked: Set_<Set<string>>;
};
type ConfirmDel = { title: string; text: string; label: string; run: () => Promise<void> };

/** The side panels and the table's confirm dialogs: a cell's detail, Dedupe, Segments, Delete, a column's panel and Enrich. */
export function sidePanels({ tableId, embed, view, cols, sel, setSel, selCell, openPanel, loadCounts, loadTable, run, dedupe, setDedupe, segs, setSegs, setViewsKey, setVs, askAI, sayAI, confirmDel, setConfirmDel, colPanel, setColPanel, openCol, setMapped, setPreview, autoOn, exportCsv, idFilter, setIdFilter, enrich, setEnrich, setChecked }: SidePanelsIn) {
  const detail = sel ? (
    <>
      <header><span>{sel.col.name}</span><button className="btn ghost small" aria-label="Close" onClick={() => { setSel(null); if (!embed) openPanel(false); }}>✕</button></header>
      <div className="pl-feed pl-detail">
        <div className="small dim">{view?.labels[sel.col.key]}{sel.col.run_condition ? ` · runs if ${condition(sel.col.run_condition)}` : ""}</div>
        {!selCell || selCell.status === "empty" ? <div className="small dim">Not run yet.</div> : (
          <>
            {!(selCell.data?.business && sel.col.config?.report) && <div style={{ fontWeight: 600 }}>{selCell.status === "done" ? selCell.display : <CellView c={selCell} col={sel.col} on={false} />}</div>}
            {selCell.data?.business && sel.col.config?.report ? <ReportView r={selCell.data} angle={angleOf(view?.rows.find((r) => r.id === sel.row)?.cells.report_angle)} />
              : selCell.data && typeof selCell.data === "object" && <CellFacts data={selCell.data} />}
          </>
        )}
        {sel.col.kind !== "input" && <CellHistory tableId={tableId} row={sel.row} col={sel.col.key} />}
        <RowComments tableId={tableId} rowId={sel.row} colKey={sel.col.key} onChange={loadCounts} />
        {sel.col.kind !== "input" && <div className="row"><button className="btn small" onClick={() => run([sel.col.key], { row_ids: [sel.row] })}>Run for this row</button><button className="btn small" onClick={() => run([sel.col.key], { only_missing: true })}>Run empty rows</button></div>}
      </div>
    </>
  ) : null;
  const dedupeModal = dedupe && view && <DedupeModal tableId={tableId} cols={cols} onClose={() => setDedupe(false)} onDone={() => { setDedupe(false); loadTable(); }} />;
  const segmentsModal = segs && <SegmentsModal tableId={tableId} onClose={() => setSegs(false)} noun={cols.some((c) => c.key === "full_name") ? "people" : cols.some((c) => c.key === "company") ? "companies" : "rows"} onSaved={(first, chosen) => { setSegs(false); setViewsKey((k) => k + 1); if (first) setVs({ ...EMPTY_VIEW, filters: first.filters as ViewSpec["filters"] }); if (chosen.length) askAI(`Write one first line per group, using each group's angle: ${chosen.map((x) => `${x.name} (${x.label}): ${x.angle}`).join("; ")}`); }} />;
  const askModal = confirmDel && (
    <Modal onClose={() => setConfirmDel(null)}>
      <h2 style={{ margin: 0 }}>{confirmDel.title}</h2>
      <div className="small dim">{confirmDel.text}</div>
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => setConfirmDel(null)}>Cancel</button><button className="btn danger" onClick={async () => { const a = confirmDel; setConfirmDel(null); await a.run(); }}>{confirmDel.label}</button></div>
    </Modal>
  );
  const panelCol = colPanel && "key" in colPanel ? cols.find((c) => c.key === colPanel.key) ?? null : null;
  const colClose = "Close";
  const colPanelEl = !colPanel ? null
    : colPanel.mode === "sources" ? <AddRowsPanel key={(colPanel as any).preset ?? "all"} preset={(colPanel as any).preset} planId={view?.table.brief?.plan_id ?? null} tableId={tableId} cols={cols} closeLabel={colClose} onClose={() => setColPanel(null)} onChanged={() => loadTable()} />
    : colPanel.mode === "add" ? <AddColumnPanel key={`${colPanel.item ?? ""}${colPanel.text ?? ""}`} preset={colPanel.item ? { item: colPanel.item, text: colPanel.text } : undefined} tableId={tableId} closeLabel={colClose} onClose={() => setColPanel(null)} onAdded={() => loadTable()} onAsk={(t) => (t ? sayAI(`Add a column: ${t}`) : askAI("Add a column that "))} onMapped={setMapped} onPreview={setPreview} tableAuto={autoOn} onSources={() => openCol({ mode: "sources" })} onExport={(as) => exportCsv(undefined, as)} />
    : !panelCol ? null
    : colPanel.mode === "edit" ? <AddColumnPanel key={`edit-${panelCol.key}`} edit={{ key: panelCol.key, name: panelCol.name, form: panelCol.config?._form }} tableId={tableId} closeLabel={colClose} onClose={() => setColPanel(null)} onAdded={() => loadTable()} onAsk={(t) => (t ? sayAI(t) : askAI(`Change the ${panelCol.name} column: `))} onMapped={setMapped} tableAuto={autoOn} />
    : colPanel.mode === "providers" ? <ProvidersPanel key={panelCol.key} tableId={tableId} col={panelCol} closeLabel={colClose} onClose={() => setColPanel(null)} onSaved={() => loadTable()} />
    : colPanel.mode === "coverage" ? <CoveragePanel key={panelCol.key} tableId={tableId} col={panelCol} closeLabel={colClose} picked={idFilter?.label ?? null} onFilter={setIdFilter} onClose={() => setColPanel(null)} onProviders={() => openCol({ mode: "providers", key: panelCol.key })} />
    : <RunSettingsPanel key={panelCol.key} tableId={tableId} col={panelCol} closeLabel={colClose} onClose={() => setColPanel(null)} onSaved={() => loadTable()} />;
  const enrichPanel = enrich ? <EnrichPanel tableId={tableId} rows={enrich} onClose={() => setEnrich(null)} onRan={() => { setChecked(new Set()); loadTable(); }} closeLabel={embed ? "Close" : "Back to Assistant"} /> : null;
  return { detail, dedupeModal, segmentsModal, askModal, panelCol, colPanelEl, enrichPanel };
}
