"use client";
import { Fragment } from "react";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { KIND, post } from "@/components/outbound-agent";
import { sliceColor } from "@/components/outbound-columns";
import { TYPE_ICON, WATERFALLS, MANUAL, condition } from "./shared";
import { toast } from "./toasts";
import type { TableState } from "./use-table";

/** The grid's header row: one header per column (fill rate, run, drag to move or resize) with its ⋯ menu, and + Add column. */
export function renderHeader(t: TableState) {
  const { tableId, embed, findHooks, setChecked, menu, setMenu, setErr, vs, setVs, setRunDlg, statusDetail, setNote, mapped, setColDlg, setOpenFilter, wfOpen, setWfOpen, setSaveDlg, busy, loadTable, run, askAI, openCol, deleteColumn, cols, anySent, shown, colBusy, preview, template, startResize, fitWidth, dragCol, setDragCol, dropCol, setDropCol, dropColumn, ADD_ITEMS, rows, allOn } = t;
  const view = t.view!;   // the header only draws once the table has rows
  return (
    <>
      <div className="pl-row pl-head" role="row" style={{ "--cols": template } as React.CSSProperties}>
        <div className="pl-num pl-check"><input type="checkbox" aria-label="Select all" checked={allOn} onChange={() => setChecked(allOn ? new Set() : new Set(rows.map((r) => r.id)))} /></div>
        <div className="pl-num" />
        {shown.map((c) => {
          const [icon, tone] = KIND[c.kind] ?? KIND.input;
          const st = view.stats[c.key];
          const sortDir = vs.sort?.col === c.key ? vs.sort.dir : vs.sorts?.find((x) => x.col === c.key)?.dir;
          const fromCol = c.kind === "formula" ? String(c.config?.expr ?? c.config?.text ?? "").match(/^\{\{(\w+)\.[\w.]+\}\}$/)?.[1] : undefined;
          return (
            <div className={`pl-h ${mapped.includes(c.key) ? "tb-mapped" : ""} ${c.kind !== "input" && st?.ran && !colBusy(c.key) ? "tb-done" : ""} ${dragCol === c.key ? "tb-dragging" : ""} ${dropCol?.key === c.key ? `tb-drop-${dropCol.side}` : ""}`} role="columnheader" key={c.id} id={`col-${c.key}`} title={c.run_condition ? `Runs if ${condition(c.run_condition)}` : undefined}
              draggable={!embed} onDragStart={(e) => { if ((e.target as HTMLElement).closest?.(".tb-resize")) { e.preventDefault(); return; } setDragCol(c.key); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", c.name); }}
              onDragEnd={() => { setDragCol(null); setDropCol(null); }}
              onDragOver={(e) => { if (!dragCol) return; e.preventDefault(); const r = e.currentTarget.getBoundingClientRect(); const side = e.clientX < r.left + r.width / 2 ? "l" : "r"; if (dropCol?.key !== c.key || dropCol.side !== side) setDropCol({ key: c.key, side }); }}
              onDrop={(e) => { e.preventDefault(); if (dropCol) dropColumn(c.key, dropCol.side); }}>
              {<span className="tb-resize" role="separator" aria-orientation="vertical" aria-label={`Resize ${c.name}`} title="Drag to resize · double-click to fit" onMouseDown={(e) => startResize(e, c)} onDoubleClick={(e) => { e.stopPropagation(); fitWidth(shown.indexOf(c), c); }} onClick={(e) => e.stopPropagation()} />}
              <b>{c.kind === "input" ? <span className="tb-tic" title={c.config?.manual ? `You fill it · ${c.config.type}` : "Imported"}><Icon name={TYPE_ICON[c.config?.type] ?? "type"} size={13} /></span> : <span className={`pl-kind ${tone}`}>{icon}</span>}<span className="grow" style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{c.name}</span>
                {fromCol && <span className="tb-tick" title={`Pulled out of ${cols.find((x) => x.key === fromCol)?.name ?? fromCol}`}><Icon name="check2" size={12} /></span>}
                {sortDir && <button type="button" className="tb-sortchip" title={`Sorted ${sortDir === "asc" ? "A → Z" : "Z → A"} · click to flip`} onClick={(e) => { e.stopPropagation(); setVs({ ...vs, sort: { col: c.key, dir: sortDir === "asc" ? "desc" : "asc" }, sorts: undefined }); }}>{sortDir === "asc" ? "↑" : "↓"}</button>}
                {statusDetail && c.kind !== "input" && st?.ran ? <button type="button" className="pl-fill link" title={`${st.found} of ${st.ran} found · see coverage`} onClick={(e) => { e.stopPropagation(); openCol({ mode: "coverage", key: c.key }); }}>{st.found}/{st.ran}</button> : null}
                {!embed && c.kind !== "input" && colBusy(c.key) && <button type="button" className="tb-colrun stop" aria-label={`Stop ${c.name}`} title={`Stop ${c.name}`} onClick={async (e) => { e.stopPropagation(); const { ok, j } = await post("/api/outbound/tableops", { action: "stop_column", table_id: tableId, key: c.key }); if (!ok) setErr(j.error); else toast(`Stopped ${c.name}`); loadTable(); }}><Icon name="square" size={10} /></button>}
                {!embed && c.kind !== "input" && <button type="button" className="tb-colrun" aria-label={`Run ${c.name}`} title={`Run ${c.name}`} onClick={(e) => { e.stopPropagation(); setRunDlg(c); }}><Icon name="play" size={12} /></button>}
                {<button type="button" className="pl-menu-btn" aria-label={`${c.name} menu`} onClick={(e) => { e.stopPropagation(); setMenu(menu === c.key ? null : c.key); }}>⋯</button>}
              </b>
              {c.kind === "waterfall" && st?.by && st.ran ? (
                <button type="button" className="pl-cov" aria-label={`${c.name} coverage`} title={Object.entries(st.by).map(([k, n]) => `${k} ${Math.round((n / st.ran) * 100)}%`).join(" · ")} onClick={(e) => { e.stopPropagation(); openCol({ mode: "coverage", key: c.key }); }}>
                  {Object.entries(st.by).sort((a, b) => b[1] - a[1]).map(([k, n], i) => <i key={k} style={{ width: `${(n / st.ran) * 100}%`, background: sliceColor(i, k) }} />)}
                </button>
              ) : <small>{view.labels[c.key] !== c.name ? view.labels[c.key] : ""}</small>}
              {c.kind === "waterfall" && <span className="tb-group" title="A waterfall: providers tried one after another">{String(c.config?.wtype ?? "") === "phone" ? "Mobile phone" : String(c.config?.wtype ?? "email").replace(/_/g, " ").replace(/^./, (x) => x.toUpperCase()).replace(/^Email$/, "Work email")} waterfall »</span>}
              {menu === c.key && (
                <div className={`pl-menu tb-colmenu ${shown.indexOf(c) < 2 ? "tb-colmenu-l" : ""}`} onClick={(e) => e.stopPropagation()}>
                  {/* Enrich first, in plain words; the menu opens inside the view. */}
                  {!embed && (() => { const k = `${c.key} ${c.name}`.toLowerCase(); const it = c.kind !== "input" ? null : /e-?mail/.test(k) ? ["work_email", "Find work emails"] : /phone|mobile/.test(k) ? ["phone", "Find phone numbers"] : /linkedin/.test(k) ? ["linkedin", "Find LinkedIn links"] : /domain|website/.test(k) ? ["domain", "Find domains"] : null;
                    return <><button title="Adds a column that uses this one's values" onClick={() => { setMenu(null); openCol({ mode: "add", ...(it ? { item: it[0] } : {}) }); }}><Icon name="plus" size={14} />{it ? it[1] : "Add a column from this one"}</button><hr /></>; })()}
                  {!embed && <>
                  <button onClick={() => { setMenu(null); setColDlg({ mode: "rename", col: c }); }}><Icon name="pen" size={14} />Rename</button>
                  {([["left", (c as any).position ?? null], ["right", (c as any).position != null ? (c as any).position + 1 : null]] as const).map(([side, at]) => <div key={side} className="tb-flyrow"><button className="tb-flybtn"><Icon name="plus" size={14} />Insert 1 column {side}<span className="grow" /><Icon name="chevron" size={12} /></button>
                    <div className="pl-menu tb-fly">{MANUAL.map(([type, label]) => <button key={type} onClick={() => { setMenu(null); setColDlg({ mode: "new", at, type }); }}><Icon name={TYPE_ICON[type]} size={14} />{label}</button>)}</div></div>)}
                  <hr /></>}
                  {c.kind !== "input" && <>
                  {!embed && (c.config?._form ? <button onClick={() => { setMenu(null); openCol({ mode: "edit", key: c.key }); }}><Icon name="pen" size={14} />Edit column</button>
                    : <button title="Made before columns could be reopened: describe the change and the Assistant makes it" onClick={() => { setMenu(null); askAI(`Change the ${c.name} column: `); }}><Icon name="pen" size={14} />Edit column…</button>)}
                  {!embed && <button onClick={async () => { setMenu(null); const { ok, j } = await busy(() => post("/api/outbound/columns", { action: "duplicate", table_id: tableId, key: c.key })); if (!ok) setErr(j.error); else setNote(`${j.name} added: run it to fill`); loadTable(); }}><Icon name="layers" size={14} />Duplicate</button>}
                  {(view?.rows ?? []).some((r) => ["queued", "running"].includes(r.cells[c.key]?.status)) && <button onClick={async () => { setMenu(null); const { ok, j } = await post("/api/outbound/tableops", { action: "stop_column", table_id: tableId, key: c.key }); if (!ok) setErr(j.error); else { setNote(`Stopped ${c.name}: ${j.stopped} ${j.stopped === 1 ? "cell" : "cells"} won't run`); loadTable(); } }}><Icon name="square" size={14} />Stop this column</button>}
                  {!embed ? <button onClick={() => { setMenu(null); setRunDlg(c); }}><Icon name="play" size={14} />Run column…</button>
                    : <><button onClick={() => { setMenu(null); run([c.key], { only_missing: true }); }}>Run empty rows</button><button onClick={() => { setMenu(null); run([c.key]); }}>Run all rows</button></>}
                  {c.kind === "waterfall" && <button onClick={() => { setMenu(null); openCol({ mode: "providers", key: c.key }); }}><Icon name="waterfall" size={14} />Edit providers</button>}
                  <button onClick={() => { setMenu(null); openCol({ mode: "coverage", key: c.key }); }}><Icon name="bars" size={14} />Coverage</button>
                  <button onClick={() => { setMenu(null); openCol({ mode: "settings", key: c.key }); }}><Icon name="clock" size={14} />When it runs</button>
                  <button onClick={() => { setMenu(null); askAI(`Change the ${c.name} column: `); }}><Icon name="sparkles" size={14} />Edit with AI</button>
                  {!embed && (c.kind === "ai" || c.kind === "research") && !c.config?.saved_id && !c.config?.report && <button onClick={() => { setMenu(null); setSaveDlg({ mode: "ai", col: c }); }}><Icon name="bookmark" size={14} />Save as agent</button>}
                  {!embed && c.config?.saved_id && <><Link className="tb-menulink" href={`/outbound/agents/${c.config.saved_id}`} onClick={() => setMenu(null)}><Icon name="bookmark" size={14} />Edit the agent</Link><button onClick={async () => { setMenu(null); const { ok, j } = await busy(() => post("/api/outbound/saved", { action: "detach", table_id: tableId, key: c.key })); if (!ok) setErr(j.error); loadTable(); }}><Icon name="link" size={14} />Detach from the agent</button></>}
                  {!embed && c.config?.step?.id ? <button title="Saves this column's settings into its recipe and updates the same column in every table that uses the recipe" onClick={async () => { setMenu(null); const { ok, j } = await busy(() => post("/api/outbound/saved", { action: "push_step", table_id: tableId, key: c.key })); if (!ok) setErr(j.error); else setNote(`Recipe updated in ${j.updated} ${j.updated === 1 ? "table" : "tables"}`); loadTable(); }}><Icon name="layers" size={14} />Update the recipe everywhere</button>
                    : !embed && <button onClick={() => { setMenu(null); setSaveDlg({ mode: "step", col: c }); }}><Icon name="layers" size={14} />Save as recipe…</button>}
                  <hr /></>}
                  <button onClick={() => { setMenu(null); setVs({ ...vs, sort: { col: c.key, dir: "asc" } }); }}><Icon name="updown" size={14} />Sort A→Z</button>
                  <button onClick={() => { setMenu(null); setVs({ ...vs, sort: { col: c.key, dir: "desc" } }); }}><Icon name="updown" size={14} />Sort Z→A</button>
                  <button onClick={() => { setMenu(null); setVs({ ...vs, filters: [...vs.filters, { col: c.key, op: "contains", value: "" }] }); setOpenFilter((n) => n + 1); }}><Icon name="filter" size={14} />Filter on this column</button>
                  <button onClick={() => { setMenu(null); setVs({ ...vs, hidden: [...vs.hidden, c.key] }); }}><Icon name="eye" size={14} />Hide column</button>
                  {!embed && <>
                  <hr />
                  {c.kind !== "input" && <button onClick={async () => { setMenu(null); const { ok, j } = await busy(() => post("/api/outbound/columns", { action: "clear", table_id: tableId, key: c.key })); if (!ok) setErr(j.error); loadTable(); }}><Icon name="x" size={14} />Clear values</button>}
                  <button className="danger" onClick={() => { setMenu(null); deleteColumn(c); }}><Icon name="x" size={14} />Delete column</button></>}
                  {embed && c.kind !== "input" && <button className="danger" onClick={() => { setMenu(null); deleteColumn(c); }}>Delete column</button>}
                </div>
              )}
            </div>
          );
        })}
        {preview && <div className="pl-h tb-preview"><b><span className="pl-kind">fx</span>{preview.name}</b><small>Preview · not saved</small></div>}
        {anySent && <div className="pl-h"><b><span className="pl-kind">→</span>Sent to</b><small>Your sending tool</small></div>}
        {findHooks && <div className="pl-h pl-decide" title="Nothing is saved until you keep it. Keep saves the company and its person to Accounts and People."><b>Decision</b></div>}
        {!embed && <div className="pl-h tb-addcol">
          <button type="button" onClick={(e) => { e.stopPropagation(); setMenu(menu === "__add" ? null : "__add"); }}><Icon name="plus" size={14} />Add column<Icon name="down" size={13} /></button>
          {menu === "__add" && <div className="pl-menu tb-addmenu" onClick={(e) => e.stopPropagation()}>
            <button onClick={() => { setMenu(null); openCol({ mode: "add" }); }}><Icon name="zap" size={14} />Add enrichment</button><hr />
            {ADD_ITEMS.map(([icon, label, item]) => label === "Waterfall"
              ? <Fragment key={label}><button onClick={(e) => { e.stopPropagation(); setWfOpen(!wfOpen); }}><Icon name={icon} size={14} />Waterfall<span className="grow" /><Icon name={wfOpen ? "down" : "chevron"} size={12} /></button>{wfOpen && <div className="tb-submenu">{WATERFALLS.map(([id, l]) => <button key={id} onClick={() => { setMenu(null); setWfOpen(false); openCol({ mode: "add", item: id }); }}>{l}</button>)}
              <button onClick={() => { setMenu(null); setWfOpen(false); openCol({ mode: "add", item: "work_email", text: "__custom" }); }}>Custom</button></div>}</Fragment>
              : <button key={label} onClick={() => { setMenu(null); openCol(item ? { mode: "add", item } : { mode: "add" }); }}><Icon name={icon} size={14} />{label}</button>)}
            <hr />
            {MANUAL.map(([type, label]) => <Fragment key={type}>{type === "checkbox" && <hr />}<button onClick={() => { setMenu(null); setColDlg({ mode: "new", at: null, type }); }}><Icon name={TYPE_ICON[type]} size={14} />{label}</button></Fragment>)}
          </div>}
        </div>}
      </div>
    </>
  );
}
