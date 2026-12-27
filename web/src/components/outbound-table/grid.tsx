"use client";
import { ICP_HREF } from "@/lib/company-links";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { CellView } from "./cell";
import { ImportCsv } from "./import-csv";
import type { TableState } from "./use-table";
import { renderHeader } from "./header";

/** The grid, or the empty state before it has rows. Only the rows on screen are drawn. */
export function renderGrid(t: TableState) {
  const { embed, findHooks, guide, shell, view, checked, sel, setSel, panel, colPanel, rowH, talkCounts, pop, setPop, popAt, moreRows, setMoreRows, focusAt, setFocusAt, addBlankRows, talk, big, loadMore, ROW_H, setScroll, openPanel, run, sayAI, openCol, cols, page, fitCol, anySent, shown, preview, template, dragRow, setDragRow, dropRow, setDropRow, sortedView, dropRowAt, parentId, runnable, rows, total, winFirst, winLast, win, title, toggle } = t;
  return (
    <>
      {!view || view.total_rows === 0 ? (
        guide ? (
          <div className="pl-empty"><div className="ob-start">
            <h2>{talk.pending === "propose_plan" ? "Check the plan on the right" : talk.spoke ? "Answer the Assistant on the right" : "Who do you want to reach?"}</h2>
            <p className="small dim" style={{ margin: 0 }}>{talk.pending === "propose_plan" ? "Nothing runs until you approve it. Ask for changes in plain words." : talk.spoke ? "Pick an answer or type your own. You'll see the plan before anything runs." : "Pick one or describe your own. You see a plan before anything runs."}</p>
            {!talk.spoke && <div className="ob-starters">{guide.starters.map((x) => <button key={x.title} type="button" className="ob-starter" title={x.ask} onClick={() => sayAI(x.ask)}><b>{x.title}</b><span>{x.sub}</span></button>)}</div>}
            {!talk.spoke && <div className="ob-startlinks"><button className="linkbtn" title={guide.icpAsk} onClick={() => sayAI(guide.icpAsk)}>Use my ICP</button><span className="dim">·</span><ImportCsv quiet /><span className="dim">·</span><Link className="linkbtn" href={ICP_HREF}>Adjust ICP</Link></div>}
          </div></div>
        ) : !embed && panel && colPanel?.mode === "sources" ? (
          // A side panel is filling this table: show what will fill in, and no second blue button.
          <div className="tb-ghost" aria-label="Empty table"><div className="tb-ghosthead">{(cols.length ? cols.map((c) => c.name) : ["Company", "Domain", "Employees", "Country"]).map((x) => <span key={x}>{x}</span>)}</div>
            <div className="tb-ghostrows"><p>Rows you pull from the panel fill in here.</p></div></div>
        ) : <div className="pl-empty"><div><h2>{embed ? "No records yet" : "Your table builds here"}</h2><p className="small" style={{ margin: 0 }}>{embed ? "Run a test to see what this play finds." : "Find people or companies, plan a list, or bring your own. Nothing is charged until you import."}</p>{!embed && <button className="btn primary" style={{ marginTop: 12 }} onClick={() => openCol({ mode: "sources" })}><Icon name="plus" size={13} />Add rows</button>}</div></div>
      ) : (
        <div className="pl-gridwrap" onScroll={(e) => { if (pop && Date.now() - popAt.current > 500) setPop(null); const el = e.currentTarget; setScroll({ top: el.scrollTop, h: el.clientHeight }); const lastVis = Math.floor((el.scrollTop + el.clientHeight) / ROW_H); if (big.current ? lastVis > rows.length - 40 && lastVis < rows.length + 300 : el.scrollTop + el.clientHeight > el.scrollHeight - 1200) loadMore(); }}>
          <div className={`pl-grid tb-h-${rowH}`} role="table" aria-label={title}>
            {renderHeader(t)}
            {win.start > 0 ? <div style={{ height: win.start * ROW_H }} aria-hidden /> : null}
            {big.current && !win.list.length && winFirst >= rows.length && <div className="pl-empty small" style={{ height: Math.max(0, (winLast - winFirst)) * ROW_H, padding: 16, boxSizing: "border-box" }}>Loading rows {(winFirst + 1).toLocaleString("en-US")}–{winLast.toLocaleString("en-US")}…</div>}
            {win.list.map((r, k) => { const i = win.start + k; return (
              <div key={r.id} role="row" className={`pl-row ${r.cells[fitCol?.key ?? ""]?.data?.verdict === "drop" || findHooks?.decisions[r.id] === "skip" ? "pl-dim" : ""} ${findHooks?.decisions[r.id] === "keep" ? "pl-kept" : ""} ${checked.has(r.id) ? "pl-picked" : ""} ${dragRow === r.id ? "tb-dragging" : ""} ${dropRow?.id === r.id ? `tb-drop-${dropRow.side}` : ""}`} style={{ "--cols": template } as React.CSSProperties}
                onDragOver={(e) => { if (!dragRow) return; e.preventDefault(); const b = e.currentTarget.getBoundingClientRect(); const side = e.clientY < b.top + b.height / 2 ? "t" : "b"; if (dropRow?.id !== r.id || dropRow.side !== side) setDropRow({ id: r.id, side }); }}
                onDrop={(e) => { if (!dragRow) return; e.preventDefault(); if (dropRow) dropRowAt(r.id, dropRow.side); }}>
                <div className="pl-num pl-check"><input type="checkbox" aria-label={`Select row ${i + 1}`} checked={checked.has(r.id)} onChange={() => toggle(r.id)} /></div>
                <div className="pl-num tb-rowgrip" draggable={!embed && !sortedView} onDragStart={(e) => { setDragRow(r.id); e.dataTransfer.effectAllowed = "move"; e.dataTransfer.setData("text/plain", String(i + 1)); }} onDragEnd={() => { setDragRow(null); setDropRow(null); }} data-rec={shell?.recordHref && (r as any).src ? shell.recordHref((r as any).src) ?? undefined : undefined} title={talkCounts[r.id] ? `${talkCounts[r.id]} open ${talkCounts[r.id] === 1 ? "comment" : "comments"}` : embed ? undefined : sortedView ? "Clear the sort to drag rows" : "Drag to move this row"}>{shell?.recordHref && (r as any).src && shell.recordHref((r as any).src) ? <Link className="pl-open" href={shell.recordHref((r as any).src)!} title="Open the record" aria-label={`Open row ${i + 1}`}>{i + 1}</Link> : i + 1}{talkCounts[r.id] ? <span className="pl-talk" aria-label="Has comments" /> : null}{(() => { const st = runnable.map((k) => r.cells[k]?.status); const d = st.some((x) => x === "error") ? "err" : st.some((x) => x === "queued" || x === "running") ? "run" : st.length && st.every((x) => x === "done" || x === "no_result" || x === "skipped") ? "ok" : ""; return d ? <span className={`tb-rowdot ${d}`} title={d === "err" ? "A cell errored" : d === "run" ? "Running" : "Every column has run"} /> : null; })()}{!embed && runnable.length > 0 && <button type="button" className="tb-rowrun" aria-label={`Run row ${i + 1}`} title="Run this row's empty cells" onClick={() => run(runnable, { only_missing: true, row_ids: [r.id] })}><Icon name="play" size={11} /></button>}</div>
                {shown.map((c, ci) => <CellView key={c.id} at={`${i}:${ci}`} focus={focusAt?.r === i && focusAt?.c === ci} domain={r.cells.domain?.status === "done" ? String(r.cells.domain.display ?? "").replace(/^https?:\/\/(www\.)?/, "").replace(/\/.*$/, "") : undefined} c={r.cells[c.key]} col={c} on={(sel?.row === r.id && sel.col.key === c.key) || (pop?.row === r.id && pop.col.key === c.key)} onOpen={(e) => { setFocusAt({ r: i, c: ci }); if (page && !c.config?.report) { const el = e.currentTarget; popAt.current = Date.now(); requestAnimationFrame(() => setPop((x) => x && { ...x, rect: el.getBoundingClientRect() })); const rect = el.getBoundingClientRect(); setPop((x) => (x?.row === r.id && x.col.key === c.key ? null : { row: r.id, col: c, rect })); return; } setSel({ row: r.id, col: c }); openPanel(true); }} onRerun={embed ? undefined : () => run([c.key], { row_ids: [r.id] })} parentHref={parentId ? `/outbound/t/${parentId}` : undefined} />)}
                {preview && <div className="pl-cell tb-preview" title={preview.values[r.id] ?? ""}><span className="v">{preview.values[r.id] ?? ""}</span></div>}
                {anySent && <div className="pl-cell" style={{ cursor: "default" }}>{view.sent[r.id] ? <span className="v"><span className="tag good">Sent</span> {view.sent[r.id]}</span> : null}</div>}
                {findHooks && <div className="pl-cell pl-decide" style={{ cursor: "default" }}>{findHooks.decisions[r.id]
                  ? <span className="v"><span className={`tag ${findHooks.decisions[r.id] === "keep" ? "good" : ""}`}>{findHooks.decisions[r.id] === "keep" ? "Kept" : "Skipped"}</span><button className="linkbtn small" onClick={() => findHooks.onDecide([r.id], null)}>Undo</button></span>
                  : <span className="v"><button className="btn small" onClick={() => findHooks.onDecide([r.id], "keep")}>Keep</button><button className="btn ghost small" aria-label="Skip" title="Skip" onClick={() => findHooks.onDecide([r.id], "skip")}><Icon name="x" size={13} /></button></span>}</div>}
                {!embed && <div className="pl-cell tb-addslot" aria-hidden />}
              </div>
            ); })}
            {(() => { const end = win.start + (win.list.length || (big.current && winFirst >= rows.length ? winLast - winFirst : 0)); return total > end ? <div style={{ height: (total - end) * ROW_H }} aria-hidden /> : null; })()}
            {rows.length === 0 && <div className="pl-empty small" style={{ padding: 40 }}>No rows match this filter.</div>}
            {page && !big.current && !shell?.addRows && <div className="tb-morerows"><button className="tb-btn" onClick={() => addBlankRows(moreRows)}><Icon name="plus" size={13} />Add</button><input className="input" type="number" min={1} max={100} aria-label="How many rows" value={moreRows} onChange={(e) => setMoreRows(Math.max(1, Math.min(100, Number(e.target.value) || 1)))} /><span className="small dim">more rows at the bottom or press N for one</span></div>}
          </div>
        </div>
      )}
    </>
  );
}
