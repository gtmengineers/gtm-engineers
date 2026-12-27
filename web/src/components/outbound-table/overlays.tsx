"use client";
import { SaveRecipeDialog } from "@/components/table-saved";
import Link from "next/link";
import { Modal } from "@/components/shell";
import { Icon } from "@/components/icons";
import { AgentPanel, post } from "@/components/outbound-agent";
import { CellPop } from "@/components/table-cell-pop";
import { ShareModal, TemplateModal } from "@/components/outbound-tabletools";
import { RunHistoryModal, TableSettingsModal } from "@/components/table-meta";
import { EXAMPLE, ago } from "./shared";
import { toast, Toasts } from "./toasts";
import { SendReview } from "./send-review";
import { RunDialog, ColumnDialog, SaveDialog, ReadOnlyTable, SandboxDialog, DepGraph } from "./dialogs";
import type { TableState } from "./use-table";

/** The side panel (cell, column, Enrich or the Assistant) and every dialog the table opens. */
export function renderOverlays(t: TableState) {
  const { tableId, threadId, embed, ask, back, guide, view, prefill, setChecked, sel, panel, review, setReview, setErr, enrich, colPanel, modal, setModal, setSchedOpen, fullOf, setFullOf, loadCounts, say, runDlg, setRunDlg, tabs, overview, setOverview, depGraph, setDepGraph, setNote, pop, setPop, colDlg, setColDlg, record, saveDlg, setSaveDlg, sbox, setSbox, router, busy, setTalk, loadTable, reportKey, setReportKey, openPanel, run, clientAction, cols, clay, scoreOn, ls, fixer, title, detail, dedupeModal, segmentsModal, askModal, colPanelEl, enrichPanel } = t;
  return (
    <>
      {panel && !embed && (
        <aside className="pl-side" aria-label={sel ? "Cell" : colPanel ? "Column" : enrich ? "Enrich" : "AI"}>
          {sel ? detail : colPanelEl ?? enrichPanel ?? (
            <AgentPanel threadId={threadId!} tableId={tableId} autoSend={ask} refreshKey={reportKey} prefill={prefill} say={say} example={back || guide ? undefined : EXAMPLE} placeholder="Ask for a change" intro={view && view.total_rows > 0 ? "Ask for a column, a filter or a fix." : undefined}
              onClose={() => openPanel(false)} onClientAction={clientAction} onChanged={loadTable} onPending={() => openPanel(true)} onThread={setTalk} />
          )}
        </aside>
      )}

      {review && <SendReview tableId={tableId} only={review === "all" ? null : review} score={scoreOn ? ls.score : null} onFix={(f) => { if (f.kind === "run_emails" || f.kind === "add_fit") setReview(null); fixer.run(f); }} fixBusy={fixer.busy} onClose={(sent) => { setReview(null); if (sent) { setChecked(new Set()); loadTable(); setReportKey(`sent:${Date.now()}`); openPanel(true); } }} />}
      {pop && view && <CellPop key={`${pop.row}:${pop.col.key}`} tableId={tableId} rowId={pop.row} col={pop.col} cell={view.rows.find((x) => x.id === pop.row)?.cells[pop.col.key]} anchor={pop.rect}
        onEdited={(was, now) => { const r = pop.row, k = pop.col.key; record({ label: `edited a ${pop.col.name} cell`, undo: async () => { await post("/api/outbound/tableops", { action: "set_cell", table_id: tableId, row_id: r, col: k, value: was }); }, redo: async () => { await post("/api/outbound/tableops", { action: "set_cell", table_id: tableId, row_id: r, col: k, value: now }); } }); }}
        onClose={() => setPop(null)} onChanged={(m) => { if (m) setErr(m); loadTable(); loadCounts(); }} onRun={() => run([pop.col.key], { row_ids: [pop.row] })} />}
      {colDlg && <ColumnDialog spec={colDlg} onClose={() => setColDlg(null)} onSave={async (b) => {
        const { ok, j } = await busy(() => post("/api/outbound/columns", colDlg.mode === "rename" ? { action: "rename", table_id: tableId, key: colDlg.col.key, name: b.name } : { action: "add_manual", table_id: tableId, name: b.name, type: b.type, options: b.options, at: colDlg.at }));
        if (!ok) return j.error as string;
        if (colDlg.mode === "rename") { const k = colDlg.col.key, was = colDlg.col.name, now = b.name; record({ label: `renamed ${was}`, undo: async () => { await post("/api/outbound/columns", { action: "rename", table_id: tableId, key: k, name: was }); }, redo: async () => { await post("/api/outbound/columns", { action: "rename", table_id: tableId, key: k, name: now }); } }); }
        else { const k = j.key, nm = j.name; record({ label: `added ${nm}`, undo: async () => { await post("/api/outbound/columns", { table_id: tableId, key: k }, "DELETE"); }, redo: async () => { await post("/api/outbound/columns", { action: "add_manual", table_id: tableId, name: nm, type: b.type, options: b.options, at: colDlg.mode === "new" ? colDlg.at : null }); } }); }
        setColDlg(null); loadTable(); return null; }} />}
      {saveDlg && view && (saveDlg.mode === "step"
        ? <SaveRecipeDialog tableId={tableId} col={saveDlg.col} cols={cols} onClose={() => setSaveDlg(null)} onDone={(m) => { setSaveDlg(null); setErr(null); toast(m); loadTable(); }} />
        : <SaveDialog tableId={tableId} spec={saveDlg} cols={cols} onClose={() => setSaveDlg(null)} onDone={(m) => { setSaveDlg(null); setErr(null); setNote(m); loadTable(); }} />)}
      {sbox && <SandboxDialog tableId={tableId} mode={sbox} onClose={() => setSbox(null)} onGo={(id) => router.push(`/outbound/t/${id}`)} />}
      {runDlg && <RunDialog tableId={tableId} col={runDlg} inflight={(view?.rows ?? []).filter((r) => ["queued", "running"].includes(r.cells[runDlg.key]?.status)).length} onClose={() => setRunDlg(null)} onRan={(m) => { setRunDlg(null); if (m) setErr(m); loadTable(); }} />}
      {clay && <Toasts />}
      {overview && <Modal onClose={() => setOverview(false)}><div className="spread"><h2 style={{ margin: 0 }}>{tabs.workbook ?? "Overview"}</h2><button className="btn ghost small" aria-label="Close" onClick={() => setOverview(false)}><Icon name="x" size={14} /></button></div>
        <table className="tb-list"><thead><tr><th>Table</th><th className="num">Rows</th><th>Last run</th></tr></thead><tbody>{(tabs.tables.length ? tabs.tables : [{ id: tableId, name: view?.table.name ?? title, rows: view?.total_rows ?? 0, last_run: (view?.runs?.[0] as any)?.created_at ?? null }]).map((t) => <tr key={t.id}><td><Link className="lnk" href={`/outbound/t/${t.id}`} onClick={() => setOverview(false)}>{t.name}</Link></td><td className="num">{(t.rows ?? 0).toLocaleString("en-US")}</td><td className="dim">{t.last_run ? ago(t.last_run) : "Never"}</td></tr>)}</tbody></table></Modal>}
      {depGraph && <DepGraph cols={cols} onClose={() => setDepGraph(false)} />}
      {askModal}{dedupeModal}{segmentsModal}{modal === "share" && <ShareModal tableId={tableId} onClose={() => setModal(null)} />}{fullOf && <ReadOnlyTable tableId={fullOf} onClose={() => setFullOf(null)} />}{modal === "runs" && <RunHistoryModal tableId={tableId} onClose={() => setModal(null)} onStopped={loadTable} />}{modal === "settings" && <TableSettingsModal tableId={tableId} cols={cols.map((c) => ({ key: c.key, name: c.name }))} onClose={() => setModal(null)} onSaved={loadTable} onSchedule={() => setSchedOpen((n) => n + 1)} />}{modal === "template" && <TemplateModal tableId={tableId} name={view?.table.name ?? "Template"} onClose={() => setModal(null)} />}
    </>
  );
}
