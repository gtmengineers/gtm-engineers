"use client";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { EMPTY_VIEW } from "@/components/outbound-tabletools";
import { plural, STEPS, TOP_MENU } from "./shared";
import { toast } from "./toasts";
import type { TableState } from "./use-table";

/** Above the grid: the Find guide's steps, the page's crumbs and Saved pill, the import and sandbox bars, the title row and the saved views. */
export function renderTop(t: TableState) {
  const { tableId, embed, back, guide, shell, view, menu, setMenu, panel, setErr, vs, setVs, setDedupe, setModal, setFullOf, preset, setPreset, naming, setNaming, saving, edited, moreRows, setMoreRows, undos, redos, undo, redo, setSbox, router, addBlankRows, busy, loadTable, openPanel, askAI, openCol, setConfirmDel, exportCsv, page, imp, crit, title, step } = t;
  return (
    <>
      {guide?.top}
      {/* Tabs on their own line; the four steps show in full until the table has rows, then shrink to one quiet line. */}
      {guide && <div className="ob-nav">{guide.tabs}<span className="grow" />{step === 3 && <span className="ob-stepline" title={STEPS.join(" → ")}>Step 4 of 4 · {STEPS[3]}</span>}</div>}
      {guide && step < 3 && <ol className="ob-steps" aria-label="How it works">{STEPS.map((x, i) => <li key={x} className={i === step ? "on" : i < step ? "done" : ""}><span>{i < step ? <Icon name="check" size={11} /> : i + 1}</span>{x}</li>)}</ol>}
      {page && <div className="tb-crumbs">
        {shell?.heading ? <span className="tb-crumb now"><b>{shell.heading.title}</b>{shell.heading.sub && <span className="dim tb-sub">{shell.heading.sub}</span>}</span>
          : <><Link className="tb-crumb" href={back?.[0] ?? "/outbound"}>{back?.[1] ?? "Home"}</Link><Icon name="chevron" size={13} /><span className="tb-crumb now"><Icon name="table" size={14} /><b title={title}>{back ? title.replace(`${back[1]} · `, "") : title}</b>{crit.length > 0 && <span className="dim tb-sub" title={crit.join(" · ")}>{crit.join(" · ")}</span>}</span></>}
        <span className="grow" />
        {shell?.heading?.actions}
        <button className="tb-btn tb-crumbbtn" onClick={() => setModal("settings")}><Icon name="gear" size={13} /><span className="tb-lbl">Table settings</span></button>
        <button className="tb-undo" aria-label="Undo" title={undos.length ? `Undo: ${undos[undos.length - 1]!.label} (⌘Z)` : "Nothing to undo"} disabled={!undos.length} onClick={undo}><Icon name="undo" size={15} /></button>
        <button className="tb-undo redo" aria-label="Redo" title={redos.length ? `Redo: ${redos[redos.length - 1]!.label} (⌘⇧Z)` : "Nothing to redo"} disabled={!redos.length} onClick={redo}><Icon name="undo" size={15} /></button>
        <span className={`tb-saved ${saving || !view ? "busy" : edited ? "edited" : ""}`} aria-live="polite">{!view ? <><span className="pl-spin" />Loading</> : saving ? <><span className="pl-spin" />Saving</> : edited ? <><Icon name="pen" size={12} />Edited</> : <><Icon name="check2" size={13} />Saved</>}</span>
      </div>}
      {page && imp && (imp.status === "running" || imp.status === "error") && <div className="tb-importbar">
        {imp.status === "running" ? <span className="pl-spin" /> : <Icon name="info" size={14} />}
        <span className="small"><b>{imp.status === "running" ? "Importing" : (imp as any).error ? `Import stopped: ${(imp as any).error}` : "Import stopped"}</b> {Number(imp.got ?? 0).toLocaleString("en-US")} of {Number(imp.want).toLocaleString("en-US")} rows{imp.status === "running" ? " · keeps going if you leave" : ""}</span>
        <span className="tb-importtrack"><i style={{ width: `${Math.min(100, (100 * Number(imp.got ?? 0)) / Math.max(1, Number(imp.want)))}%` }} /></span>
        {imp.status === "running" && <button className="tb-btn" onClick={async () => { await post("/api/outbound/tableops", { action: "stop_import", table_id: tableId }); loadTable(); }}>Stop</button>}
      </div>}
      {page && view?.table.brief?.sandbox_of && <div className="tb-sandbox"><Icon name="layers" size={14} /><b>Sandbox mode</b>
        {/* Sandbox: Test data | All data (View-only), + Add test data, leave with a confirm. */}
        <span className="tb-sbtabs" role="tablist"><button role="tab" aria-selected className="on">Test data <span className="dim">{view.total_rows}</span></button><button role="tab" aria-selected={false} title="Every row of the real table, to look at" onClick={() => setFullOf(view.table.brief.sandbox_of)}>All data (View-only)</button></span>
        <span className="tiny dim">Nothing is sent from here.</span><span className="grow" />
        <span className="pl-more"><button className="btn small ghost" onClick={(e) => { e.stopPropagation(); setMenu(menu === "__sbadd" ? null : "__sbadd"); }}><Icon name="plus" size={12} />Add test data</button>
          {menu === "__sbadd" && <div className="pl-menu tb-sbadd" onClick={(e) => e.stopPropagation()}>
            <label className="spread small"><span>How many rows</span><input className="input" type="number" min={1} max={50} style={{ width: 64 }} value={moreRows} onChange={(e) => setMoreRows(Math.max(1, Math.min(50, Number(e.target.value) || 1)))} /></label>
            {(["random", "first"] as const).map((pk) => <button key={pk} onClick={async () => { setMenu(null); const { ok, j } = await busy(() => post("/api/outbound/tableops", { action: "sandbox_add", table_id: tableId, n: moreRows, pick: pk })); if (!ok) setErr(j.error); else toast(`Added ${plural(j.added, "test row")}`); loadTable(); }}>{pk === "random" ? "Random set" : "Top rows"}<span className="tiny dim"> · from the real table</span></button>)}
            <button onClick={() => { setMenu(null); addBlankRows(1); }}>An empty row<span className="tiny dim"> · type a case of your own</span></button>
          </div>}</span>
        <button className="btn small ghost" aria-label="Sandbox settings" title="Sandbox settings" onClick={() => setModal("settings")}><Icon name="gear" size={13} /></button>
        <button className="btn small" onClick={() => setConfirmDel({ title: "Leave sandbox mode?", text: "The sandbox and its test rows are discarded. The real table doesn't change.", label: "Leave sandbox", run: async () => { const { ok, j } = await busy(() => post("/api/outbound/tableops", { action: "sandbox_discard", table_id: tableId })); if (ok) router.push(`/outbound/t/${j.table_id}`); else setErr(j.error); } })}>Leave sandbox</button>
        <button className="btn small primary" onClick={() => setSbox("apply")}>Apply changes…</button></div>}
      {!embed && !page && <div className="pl-top">
        <div className="pl-titlebox">
          {shell?.heading ? <><div className="row" style={{ gap: 8, alignItems: "baseline", flexWrap: "nowrap", minWidth: 0 }}><h1>{shell.heading.title}</h1><span className="small dim" style={{ whiteSpace: "nowrap" }}>{(view?.total_rows ?? 0).toLocaleString("en-US")}</span></div>{shell.heading.sub && <div className="pl-crit">{shell.heading.sub}</div>}</> : guide ? <h1 title={view && view.total_rows > 0 && title !== "Untitled table" ? `Find · ${title}` : undefined}>Find{view && view.total_rows > 0 && title !== "Untitled table" ? <span className="dim" style={{ fontWeight: 400 }}> · {title}</span> : null}</h1>
            : <><Link className="phback" href={back?.[0] ?? "/outbound"}><Icon name="back" size={14} />{back?.[1] ?? "Home"}</Link><div className="row" style={{ gap: 8, alignItems: "baseline", flexWrap: "nowrap", minWidth: 0 }}><h1 title={back ? title.replace(`${back[1]} · `, "") : title}>{back ? title.replace(`${back[1]} · `, "") : title}</h1><span className="small dim" style={{ whiteSpace: "nowrap" }}>{(view?.total_rows ?? 0).toLocaleString("en-US")} rows</span></div></>}
          {crit.length > 0 && <div className="pl-crit" title={crit.join(" · ")}>{crit.join(" · ")}</div>}
        </div>
        {shell?.heading?.actions}
        {!panel && <button className="btn small" style={{ whiteSpace: "nowrap" }} onClick={() => openPanel(true)}>✦ Ask AI</button>}
        <button className={`btn small ${view && view.total_rows > 0 && !embed ? "" : "primary"}`} style={{ whiteSpace: "nowrap" }} onClick={() => openCol({ mode: "add" })}>+ Add enrichment</button>
        <span className="pl-more">
          <button className="btn small ghost" aria-label="More" title="More" onClick={(e) => { e.stopPropagation(); setMenu(menu === TOP_MENU ? null : TOP_MENU); }}>⋯</button>
          {menu === TOP_MENU && <div className="pl-menu" onClick={(e) => e.stopPropagation()}>
            <button disabled={!view?.total_rows} onClick={() => { setMenu(null); exportCsv(); }}>Export CSV</button>
            <button disabled={!view?.total_rows} onClick={() => { setMenu(null); setDedupe(true); }}>Remove duplicates…</button>
            <button onClick={() => { setMenu(null); setModal("share"); }}>Share a read-only link…</button>
            <button onClick={() => { setMenu(null); setModal("template"); }}>Save as template…</button>
            {guide && <button onClick={() => { setMenu(null); askAI("Change who this table finds: "); }}>Change who it finds</button>}
          </div>}
        </span>
      </div>}
      {shell?.presets && shell.presets.length > 0 && <div className="pl-segchips" role="tablist" aria-label="Views">
        <button role="tab" aria-selected={!preset} className={!preset ? "on" : ""} onClick={() => { setPreset(null); setVs(EMPTY_VIEW); }}>All<span className="dim">{view?.total_rows ?? ""}</span></button>
        {shell.presets.map((p) => <button key={p.id} role="tab" aria-selected={preset === p.id} className={preset === p.id ? "on" : ""} title={p.title} onClick={() => { setPreset(p.id); setVs({ ...EMPTY_VIEW, ...p.spec }); }}>{p.label}{p.count !== undefined && <span className="dim">{p.count}</span>}</button>)}
        {shell.onSavePreset && vs.filters.length > 0 && !preset && <button onClick={() => setNaming("")}>+ Save as segment</button>}
        {naming !== null && <span className="row" style={{ gap: 4 }}><input className="input" autoFocus style={{ width: 180, padding: "3px 8px" }} placeholder="Segment name" value={naming} onChange={(e) => setNaming(e.target.value)} onKeyDown={async (e) => { if (e.key === "Enter" && naming.trim()) { await shell.onSavePreset!(naming.trim(), vs); setNaming(null); } if (e.key === "Escape") setNaming(null); }} /></span>}
      </div>}
    </>
  );
}
