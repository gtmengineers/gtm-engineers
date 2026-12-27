"use client";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { ListScoreChip } from "@/components/outbound-listscore";
import { ViewBar } from "@/components/outbound-tabletools";
import { SchedulesButton } from "@/components/table-schedules";
import { TOP_MENU } from "./shared";
import { IcpChip } from "./icp-chip";
import { toast } from "./toasts";
import type { TableState } from "./use-table";

/** The toolbar over the grid: bulk actions for picked rows, or Auto-run, schedules, filters, columns, search and the ⋯ menu. */
export function renderToolbar(t: TableState) {
  const { tableId, embed, findHooks, shell, view, find, setFind, filter, setFilter, checked, setChecked, menu, setMenu, sel, setSel, panel, setReview, enrich, setEnrich, colPanel, setColPanel, idFilter, setIdFilter, vs, setVs, setDedupe, setSegs, viewsKey, setModal, schedOpen, rowH, pickRowH, live, setLive, statusDetail, setStatusDetail, keepPref, setDepGraph, searchOpen, setSearchOpen, openFilter, record, setSbox, busy, big, loadTable, openPanel, run, openEnrich, openCol, archiveRows, deleteRows, exportCsv, setAutoRun, cols, clay, fitCol, canSend, setErr, scoreOn, ls, fixer, shown, runnable, autoOn, FILTERS, rows } = t;
  return (
    <>
      <div className={`pl-bar ${clay ? "tb-tools" : ""} ${checked.size > 0 ? "sel" : ""}`}>
        {checked.size > 0 && findHooks ? (
          <>
            <b className="small">{checked.size} selected</b>
            <button className="btn small" title="Saves each company and its person to Accounts and People" onClick={() => { findHooks.onDecide([...checked], "keep"); setChecked(new Set()); }}>Keep {checked.size}</button>
            <button className="btn small" onClick={() => { findHooks.onDecide([...checked], "skip"); setChecked(new Set()); }}>Skip</button>
            <button className="btn small" title="Add a decision maker, email, news, hiring, tech stack, funding or your own question to these rows" onClick={openEnrich}><Icon name="sparkles" size={13} />Enrich</button>
            <button className="btn small" title="Saves them and adds them to a play" onClick={() => findHooks.onPlay([...checked])}>Add to a play</button>
            <button className="btn small" onClick={() => exportCsv(checked)}>Export CSV</button>
            <button className="btn ghost small" onClick={() => setChecked(new Set())}>Clear</button>
          </>
        ) : checked.size > 0 ? (
          <>
            <b className="small">{checked.size} selected</b>
            <button className="btn small primary" title="Add a decision maker, email, news, hiring, tech stack, funding or your own question to these rows" onClick={openEnrich}><Icon name="sparkles" size={13} />Enrich {checked.size}</button>
            {shell?.bulk?.((view?.rows ?? []).filter((r) => checked.has(r.id)), () => setChecked(new Set()))}
            {runnable.length > 0 && <button className="btn small" onClick={() => run(cols.filter((c) => c.kind !== "input").map((c) => c.key), { only_missing: true, row_ids: [...checked] })}>Run empty rows</button>}
            {canSend && <button className="btn small" onClick={() => setReview([...checked])}>Send to your sending tool</button>}
            <button className="btn small" onClick={() => exportCsv(checked)}>Export</button>
            <button className="btn small" title={filter === "archived" ? "Put them back in the table" : "Hide them from the table; Show › Archived brings them back"} onClick={() => archiveRows(filter === "archived")}>{filter === "archived" ? "Restore" : "Archive"}</button>
            <button className="btn small danger" onClick={deleteRows}>Delete</button>
            <button className="btn ghost small" onClick={() => setChecked(new Set())}>Clear</button>
          </>
        ) : clay ? (
          <>
            <span className="pl-more"><button className={`tb-btn ${autoOn ? "on" : ""}`} title={autoOn ? "On: new rows run every column by themselves." : "Off: new rows wait until you click Run."} onClick={(e) => { e.stopPropagation(); setMenu(menu === "__auto" ? null : "__auto"); }}><Icon name="refresh" size={14} /><span className="tb-keeplbl">Auto-run</span> <span className="dim">{autoOn ? "On" : "Off"}</span></button>
              {menu === "__auto" && <div className="pl-menu tb-autopop" onClick={(e) => e.stopPropagation()}>
                <div className="spread"><b className="small">Auto-run</b><button type="button" role="switch" aria-checked={autoOn} aria-label="Auto-run" className={`wf-switch ${autoOn ? "on" : ""}`} onClick={() => setAutoRun(!autoOn)}><i /></button></div>
                <span className="tiny dim">{autoOn ? "On: new rows run every column by themselves." : "Off: new rows wait until you click Run. Cells already queued still run."}</span>
                {autoOn && <label className="row small tb-keep"><input type="checkbox" checked={!!view?.table.brief?.keep_results} onChange={async (e) => { await busy(() => post("/api/outbound/tableops", { action: "keep_results", table_id: tableId, on: e.target.checked })); record({ label: "changed Keep existing results", undo: async () => { await post("/api/outbound/tableops", { action: "keep_results", table_id: tableId, on: !e.target.checked }); }, redo: async () => { await post("/api/outbound/tableops", { action: "keep_results", table_id: tableId, on: e.target.checked }); } }); loadTable(); }} /><span className="col" style={{ gap: 1 }}><span>Keep existing results</span><span className="tiny dim">Only errored, empty and new cells run. A completed answer is left alone even when one of its inputs changes.</span></span></label>}
              </div>}</span>
            <SchedulesButton tableId={tableId} columns={cols.filter((c) => !["input", "action", "wait"].includes(c.kind)).map((c) => ({ key: c.key, name: c.name }))} openSignal={schedOpen} refreshKey={colPanel ? 1 : 0} onEdit={(key) => setColPanel({ mode: "settings", key })} onRan={loadTable} />
            {view && view.total_rows > 0 && <ViewBar key={viewsKey} tableId={tableId} cols={cols} spec={vs} onChange={setVs} icons openFilter={openFilter} presets={FILTERS.filter(([id, , test]) => id === "all" || id === filter || view.rows.some(test)).map(([id, label, test]) => ({ id, label, count: view.rows.filter(test).length, on: filter === id && id !== "all", pick: () => setFilter(id) }))} />}
            <span className="pl-more"><button className="tb-btn tb-count" title="Show or hide columns" onClick={(e) => { e.stopPropagation(); setMenu(menu === "__cols" ? null : "__cols"); }}><Icon name="columns" size={14} /><b className={vs.hidden.length ? "acc" : ""}>{shown.length}/{cols.length}</b><span className="tb-lbl">columns</span></button>
              {menu === "__cols" && <div className="pl-menu tb-colvis" onClick={(e) => e.stopPropagation()}>
                {cols.map((c) => <label key={c.key}><input type="checkbox" checked={!vs.hidden.includes(c.key)} onChange={(e) => setVs({ ...vs, hidden: e.target.checked ? vs.hidden.filter((k) => k !== c.key) : [...vs.hidden, c.key] })} />{c.name}</label>)}
                <div className="row" style={{ gap: 8, padding: "6px 8px" }}><button className="linkbtn small" onClick={() => setVs({ ...vs, hidden: [] })}>Show all</button><button className="linkbtn small" onClick={() => setVs({ ...vs, hidden: cols.filter((c) => c.kind !== "input" ? false : !["company", "domain", "full_name", "name"].includes(c.key)).map((c) => c.key) })}>Only key columns</button></div>
              </div>}</span>
            <span className="tb-btn tb-count" title="Rows showing / rows in the table"><Icon name="rows" size={14} /><b>{(big.current ? (view as any)?.matching ?? rows.length : rows.length).toLocaleString("en-US")}/{(view?.total_rows ?? 0).toLocaleString("en-US")}</b><span className="tb-lbl">rows</span></span>
            {(vs.filters.some((f) => ["filled", "empty"].includes(f.op) || String(f.value ?? "").trim()) || vs.sort || find || filter !== "all" || idFilter) && <button className="tb-reset" title="Clear filters, sort and search" onClick={() => { setVs({ ...vs, filters: [], sort: null }); setFind(""); setSearchOpen(false); setFilter("all"); setIdFilter(null); }}>Clear all</button>}
            {searchOpen || find ? <input aria-label="Search rows" className="input tb-search" autoFocus placeholder="Search all cells (⌘F)" value={find} onChange={(e) => setFind(e.target.value)} onBlur={() => !find && setSearchOpen(false)} onKeyDown={(e) => { if (e.key === "Escape") { setFind(""); setSearchOpen(false); } }} />
              : <button className="tb-btn icon" aria-label="Search rows" title="Search every cell" onClick={() => setSearchOpen(true)}><Icon name="search" size={14} /></button>}
            {filter !== "all" && <button className="tb-btn on" title="Showing a preset · click to show every row" onClick={() => setFilter("all")}>{FILTERS.find(([id]) => id === filter)?.[1] ?? "Preset"}<Icon name="x" size={12} /></button>}
            {idFilter && <span className="tag">{idFilter.label} · {idFilter.ids.length}<button className="linkbtn small" style={{ marginLeft: 6 }} aria-label="Show all rows" onClick={() => setIdFilter(null)}>✕</button></span>}
            {view && view.total_rows >= 10 && <button className="tb-btn tb-hide-narrow" title="Groups of rows that share a fact, with a count and an angle" onClick={() => setSegs(true)}>✦ Segments</button>}
            {scoreOn && ls.score && <ListScoreChip s={ls.score} onFix={fixer.run} busy={fixer.busy} err={fixer.err} />}
            {embed && fitCol && view && view.total_rows > 0 && <span className="chips tb-quick" role="radiogroup" aria-label="Show rows">{FILTERS.filter(([id]) => id === "all" || id === "fit" || id === "unsure").map(([id, label, test]) => <button key={id} role="radio" aria-checked={filter === id} className={filter === id ? "on" : ""} onClick={() => setFilter(id)}>{label}<span className="dim"> {view.rows.filter(test).length}</span></button>)}</span>}
            {!embed && !String(shell?.steps ?? "").startsWith("abm") && <IcpChip tableId={tableId} />}
            <span className="grow" />
            {!embed && canSend && !String(shell?.steps ?? "").startsWith("abm") && <button className="tb-btn" onClick={() => setReview("all")}><Icon name="send" size={14} /><span className="tb-lbl">Review &amp; send</span></button>}
            <button className="tb-btn" title="Add a column: enrichments, AI, signals, tools" onClick={() => openCol({ mode: "add" })}><Icon name="plus" size={14} /><span className="tb-lbl">Add column</span></button>
            <span className="pl-more">
              <button className="tb-btn icon" aria-label="More" title="More" onClick={(e) => { e.stopPropagation(); setMenu(menu === TOP_MENU ? null : TOP_MENU); }}><Icon name="dots" size={15} /></button>
              {menu === TOP_MENU && <div className="pl-menu tb-topmenu" style={{ right: 0, left: "auto" }} onClick={(e) => e.stopPropagation()}>
                <button disabled={!view?.total_rows} onClick={() => { setMenu(null); exportCsv(); }}><Icon name="out" size={14} />Download CSV</button>
                <button disabled={!view?.total_rows} onClick={() => { setMenu(null); exportCsv(undefined, "xlsx"); }}><Icon name="file" size={14} />Download Excel</button>
                <button disabled={!view?.total_rows} onClick={() => { setMenu(null); setDedupe(true); }}><Icon name="merge" size={14} />Remove duplicates…</button>
                {!embed && !shell && <button disabled={!view?.total_rows} title="Each company goes to Accounts and each person to People" onClick={async () => { setMenu(null); const { ok, j } = await busy(() => post("/api/outbound/tableops", { action: "save_records", table_id: tableId })); if (!ok) return setErr(j.error); toast(`Saved ${j.companies} ${j.companies === 1 ? "company" : "companies"} and ${j.people} ${j.people === 1 ? "person" : "people"} to Accounts and People`); }}><Icon name="users" size={14} />Save to Accounts and People</button>}
                <div className="tb-flyrow"><button className="tb-flybtn"><Icon name="share" size={14} />Share<span className="grow" /><Icon name="chevron" size={12} /></button>
                  <div className="pl-menu tb-fly"><button onClick={() => { setMenu(null); setModal("share"); }}><b>Share table URL</b><span className="tiny dim">A read-only link anyone can open</span></button><button onClick={() => { setMenu(null); setModal("template"); }}><b>Turn into template</b><span className="tiny dim">The columns, without the rows, to start new tables</span></button></div></div>
                <button onClick={() => { setLive(!live); keepPref("tb-live", !live); }}><Icon name="play" size={14} />View: {live ? "Live" : "Paused"}</button>
                <button title="Which columns feed which" onClick={() => { setMenu(null); setDepGraph(true); }}><Icon name="branch" size={14} />Column map</button>
                <label className="tb-menurow" title="Show done, waiting and failed counts under each column name"><span className="small row" style={{ gap: 8 }}><Icon name="bars" size={14} />Column status</span><button type="button" role="switch" aria-checked={statusDetail} aria-label="Column status detail" className={`wf-switch ${statusDetail ? "on" : ""}`} onClick={() => { setStatusDetail(!statusDetail); keepPref("tb-status-detail", !statusDetail); }}><i /></button></label>
                {!view?.table.brief?.sandbox_of && <button title="Try changes on a copy with a few rows, then apply them here or discard" onClick={() => { setMenu(null); setSbox("make"); }}><Icon name="layers" size={14} />Try changes safely…</button>}
                <button onClick={() => { setMenu(null); setModal("runs"); }}><Icon name="history" size={14} />Run history</button>
                <button onClick={() => { setMenu(null); setModal("settings"); }}><Icon name="gear" size={14} />Table settings…</button>
                {embed && <Link className="tb-menulink" href={`/outbound/t/${tableId}`} onClick={() => setMenu(null)}><Icon name="out" size={14} />Open as its own table</Link>}
                <div className="tb-menurow tb-rowh"><span className="small dim">Row height</span><span className="chips">{(["short", "medium", "tall"] as const).map((h) => <button key={h} className={rowH === h ? "on" : ""} onClick={() => pickRowH(h)}>{h === "short" ? "Short" : h === "medium" ? "Medium" : "Tall"}</button>)}</span></div>
              </div>}
            </span>
            <button className={`tb-btn tb-ai ${panel && !sel && !colPanel && !enrich ? "on" : ""}`} onClick={() => { if (embed) { embed.onAsk(""); return; } if (panel && !sel && !colPanel && !enrich) openPanel(false); else { setSel(null); setColPanel(null); setEnrich(null); openPanel(true); } }}><Icon name="sparkles" size={14} /><span className="tb-lbl">Assistant</span></button>
          </>
        ) : (
          <>
            <input aria-label="Search rows" className="input" placeholder="Search rows" value={find} onChange={(e) => setFind(e.target.value)} />
            <span className="pl-chiprow">{view && view.total_rows > 0 && FILTERS.filter(([id, , test]) => id !== "all" && (id === filter || view.rows.some(test))).length > 0 && <span className="chips" role="radiogroup" aria-label="Show rows">{FILTERS.filter(([id, , test]) => id === "all" || id === filter || view.rows.some(test)).map(([id, label, test]) => <button key={id} role="radio" aria-checked={filter === id} className={filter === id ? "on" : ""} onClick={() => setFilter(id)}>{label}{id !== "all" ? <span className="dim"> {view.rows.filter(test).length}</span> : ""}</button>)}</span>}{idFilter && <span className="tag" style={{ marginLeft: 6 }}>{idFilter.label} · {idFilter.ids.length}<button className="linkbtn small" style={{ marginLeft: 6 }} aria-label="Show all rows" onClick={() => setIdFilter(null)}>✕</button></span>}</span>
            {view && view.total_rows > 0 && <ViewBar key={viewsKey} tableId={tableId} cols={cols} spec={vs} onChange={setVs} />}
            {view && view.total_rows >= 10 && <button className="btn small ghost" title="Groups of rows that share a fact, with a count and an angle" onClick={() => setSegs(true)}>✦ Segments</button>}
            {scoreOn && ls.score && <ListScoreChip s={ls.score} onFix={fixer.run} busy={fixer.busy} err={fixer.err} />}
            <span className="grow" />
            {embed && <><button className="btn small" onClick={() => openCol({ mode: "add" })}>+ Add enrichment</button><button className="btn small" disabled={!view?.total_rows} onClick={() => exportCsv()}>Export CSV</button><Link className="btn small ghost" href={`/outbound/t/${tableId}`} title="Open this run's table on its own"><Icon name="out" size={13} /></Link></>}
          </>
        )}
      </div>
    </>
  );
}
