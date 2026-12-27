"use client";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { walletOn } from "@/lib/mode";
import { post } from "@/components/outbound-agent";
import type { TableState } from "./use-table";

/** The status bar under the grid (rows, errors, running, Stop, History) and the sheet tabs along the bottom. */
export function renderStatusBar(t: TableState) {
  const { linked, tableId, embed, view, err, setErr, setModal, autoScroll, setAutoScroll, keepPref, tabs, setTabs, setOverview, dragTab, setDragTab, note, focusAt, router, addBlankRows, busy, big, running, openCol, stopRuns, page, clay, rows, title } = t;
  return (
    <>
      {view && view.total_rows > 0 && (
        <div className="pl-foot">
          {clay && !t.shell?.addRows && <button className="tb-btn" title="Add one empty row (N)" onClick={() => addBlankRows(1)}><Icon name="plus" size={13} />New row <kbd className="tb-kbd">N</kbd></button>}
          <span><b>{(big.current ? (view as any).matching ?? rows.length : rows.length).toLocaleString("en-US")}</b>{(big.current ? (view as any).matching : rows.length) !== view.total_rows ? ` of ${view.total_rows.toLocaleString("en-US")}` : ""} {view.total_rows === 1 ? "row" : "rows"}</span>
          {!clay && running && <span><span className="pl-spin" />{view.runs.filter((r) => r.status === "running").map((r) => `${r.done}/${r.total}`).join(", ")} cells</span>}
          {err && <span style={{ color: "var(--bad)" }}>{err}</span>}
          {note && !err && <span className="tb-status ok"><Icon name="check2" size={13} />{note}</span>}
          {page && focusAt && <span className="tiny dim">1 cell selected · ⌘C to copy · ↵ to open cell</span>}
          <span className="grow" />
          {clay && <button className={`tb-btn ${autoScroll ? "on" : ""}`} title="Follow the rows as they fill in" onClick={() => { setAutoScroll(!autoScroll); keepPref("tb-autoscroll", !autoScroll); }}><Icon name="updown" size={13} />Auto scroll {autoScroll ? "on" : "off"}</button>}
          {!embed && t.shell?.addRows ? <Link className="tb-btn" href={t.shell.addRows.href}><Icon name="plus" size={13} />{t.shell.addRows.label}</Link> : !embed && <button className="tb-btn" onClick={() => openCol({ mode: "sources" })} title="Find people or companies, plan a list, import, or bring rows from your tools"><Icon name="plus" size={13} />Add rows</button>}
          {clay && (running ? <>
            <span className="tb-status"><span className="pl-spin" />Running {view.runs.filter((r) => r.status === "running").reduce((n, r) => n + (r.total - r.done), 0).toLocaleString("en-US")} cells</span>
            <button className="tb-btn" onClick={stopRuns}><Icon name="square" size={12} />Stop</button>
          </> : (() => {
            // Honest when idle: cells on hold (wallet, your AI) or never run aren't "up to date".
            const cells = view.rows.filter((r) => !r.archived).flatMap((r) => Object.values(r.cells));
            const hold = cells.filter((c) => c.status === "on_hold").length;
            const notRun = view.columns.filter((c) => c.kind !== "input" && view.rows.some((r) => !r.archived && (!r.cells[c.key] || r.cells[c.key]!.status === "empty"))).length;
            return hold ? <span className="tb-status" style={{ color: "var(--wn)" }} title={walletOn() ? "Waiting on your wallet or your AI: the filter “On hold” shows them" : "Waiting on your AI or a budget: the filter “On hold” shows them"}>{hold} cell{hold === 1 ? "" : "s"} on hold</span>
              : notRun ? <span className="tb-status" title="Use Run on the column">{notRun} column{notRun === 1 ? "" : "s"} not run yet</span>
              : <span className="tb-status ok"><Icon name="check2" size={13} />Table up to date</span>;
          })())}
          {clay && <button className="tb-btn tb-histbtn" title="Run history" onClick={() => setModal("runs")}><Icon name="history" size={13} />History</button>}
        </div>
      )}
      {page && (() => {
        // Sheet tabs: Overview, every table in the workbook (and linked tables), + Add; drag to reorder.
        const list = [...tabs.tables.map((t) => ({ id: t.id, name: t.name })), ...linked.filter((l) => !tabs.tables.some((t) => t.id === l.id))];
        if (!list.some((t) => t.id === tableId)) list.unshift({ id: tableId, name: view?.table.name ?? title });
        return <nav className="tb-tabs" aria-label="Sheets">
          <button type="button" className="tb-tabbtn" onClick={() => setOverview(true)}><Icon name="grid" size={13} />Overview</button>
          {list.map((t) => <Link key={t.id} href={`/outbound/t/${t.id}`} draggable={tabs.tables.length > 1} onDragStart={() => setDragTab(t.id)} onDragEnd={() => setDragTab(null)} onDragOver={(e) => dragTab && e.preventDefault()}
            onDrop={async (e) => { e.preventDefault(); if (!dragTab || dragTab === t.id) return; const ids = list.map((x) => x.id).filter((x) => x !== dragTab); ids.splice(ids.indexOf(t.id), 0, dragTab); setTabs({ ...tabs, tables: ids.map((id) => tabs.tables.find((x) => x.id === id)).filter(Boolean) as any }); await post("/api/outbound/tableops", { action: "move_tabs", table_id: tableId, ids }); }}
            className={t.id === tableId ? "on" : ""} aria-current={t.id === tableId ? "page" : undefined}>{tabs.tables.length > 1 && <span className="tb-tabgrip" aria-hidden>⋮⋮</span>}<Icon name="table" size={13} />{t.name}{t.id === tableId && <span role="button" tabIndex={0} className="tb-tabmenu" aria-label="Sheet menu" onClick={(e) => { e.preventDefault(); e.stopPropagation(); setModal("settings"); }}><Icon name="down" size={11} /></span>}</Link>)}
          <button type="button" className="tb-tabbtn" title="A new table in this folder" onClick={async () => { const { ok, j } = await busy(() => post("/api/outbound/tableops", { action: "add_sheet", table_id: tableId })); if (ok) router.push(`/outbound/t/${j.id}`); else setErr(j.error); }}><Icon name="plus" size={13} />Add</button>
        </nav>; })()}
    </>
  );
}
