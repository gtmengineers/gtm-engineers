"use client";
import { t, msg, tx, tn } from "@/lib/i18n";

// The table's side panels (one at a time, right of the grid): Add column catalog → setup, cell details, coverage,
// filter (and / or), sort (several), columns, runs, settings, remove duplicates (with preview), try on a copy,
// rows in (webhook + scheduled sources), keyboard shortcuts.
import { DatePicker } from "@/components/agent-ui/base/date-picker/date-picker";
import { parseDate } from "@internationalized/date";
import { RiArrowDownLine, RiArrowUpLine, RiDeleteBinLine, RiDraggable, RiEyeLine, RiEyeOffLine, RiLockLine, RiSearchLine } from "@remixicon/react";
import { useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { Field, Grp, Pay, Quiet, Rw, Select, Side, Toggle } from "./bits";
import { CATALOG, CATALOG_TABS, SUGGESTED, catalogItem, type CatalogItem, type CatalogTab } from "./catalog";
import { asCell, cellText, type CellIn, type TCol, type TRow } from "./types";

export type FilterOp = "contains" | "is" | "is not" | "is empty" | "is not empty" | "=" | ">" | "<" | "before" | "after" | "on";
export type Filter = { col: string; op: FilterOp; value: string; join: "and" | "or" };
/** The rules a column offers, by what it holds: words, numbers, dates or a pick list. */
export function filterKind(c?: TCol): "text" | "number" | "date" | "pick" {
  if (!c) return "text";
  if (c.kind === "number" || c.kind === "score" || c.num) return "number";
  if (c.kind === "date") return "date";
  if (c.kind === "pick" || c.kind === "checkbox" || c.options?.length) return "pick";
  return "text";
}
export const FILTER_OPS: Record<ReturnType<typeof filterKind>, FilterOp[]> = {
  text: [msg("contains"), msg("is"), msg("is not"), msg("is empty"), msg("is not empty")],
  number: ["=", ">", "<", msg("is empty"), msg("is not empty")],
  date: [msg("on"), msg("before"), msg("after"), msg("is empty"), msg("is not empty")],
  pick: [msg("is"), msg("is not"), msg("is empty"), msg("is not empty")],
};
export type Sort = { col: string; dir: "asc" | "desc" };

/* ------------------------------------------------------------------ Add column */

export function CatalogPanel({ onClose, onPick }: { onClose: () => void; onPick: (id: string) => void }) {
  const [tab, setTab] = useState<CatalogTab>(msg("Suggested"));
  const [q, setQ] = useState("");
  const [desc, setDesc] = useState("");
  const items = q ? CATALOG.filter((c) => `${c.label} ${c.line}`.toLowerCase().includes(q.toLowerCase())) : tab === "Suggested" ? SUGGESTED.map((id) => catalogItem(id)!) : CATALOG.filter((c) => c.tab === tab);
  return (
    <Side title={t("Add column")} sub={t("Every kind of column; each paid step shows its price on its button")} onClose={onClose}>
      <label className="flex h-10 items-center gap-2 rounded-xl bg-background-secondary-default px-3 max-lg:h-11">
        <RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden />
        <input aria-label={t("Find a column")} placeholder={t("Find a column")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
      </label>
      <form className="flex flex-col gap-2" onSubmit={(e) => { e.preventDefault(); if (desc.trim()) onPick("ai"); }}>
        <Field label={t("Describe a column")} placeholder={t("e.g. does the company have an in-house lawyer?")} value={desc} onChange={setDesc} />
        {desc.trim() && <div><Pay label={t("Make this column")} onClick={() => onPick("ai")} /></div>}
      </form>
      {!q && (
        <div role="group" aria-label={t("Column kinds")} className="flex flex-wrap gap-1">
          {CATALOG_TABS.map((item) => <button key={item} type="button" aria-pressed={tab === item} onClick={() => setTab(item)} className={cx("h-9 cursor-pointer rounded-full px-3 text-body-2-medium max-lg:h-11", tab === item ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(item)}</button>)}
        </div>
      )}
      <Grp>{items.map((c) => <Rw key={c.id} label={tx(c.label)} sub={tx(c.line)} value={c.dest === "soon" ? t("Coming soon") : c.dest === "key" ? t("Your key") : undefined} onClick={() => onPick(c.id)} />)}</Grp>
    </Side>
  );
}

export function SetupPanel({ id, onClose, onBack, onAdd, cols }: { id: string; onClose: () => void; onBack: () => void; onAdd: (item: CatalogItem, run: boolean) => void; cols: TCol[] }) {
  const it = catalogItem(id) ?? CATALOG[0]!;
  const [auto, setAuto] = useState(true);
  const [tools, setTools] = useState(it.tools?.map((t) => ({ ...t, on: true })) ?? []);
  const [verify, setVerify] = useState(true);
  const [region, setRegion] = useState<string>(msg("United States"));
  const [onNew, setOnNew] = useState(false);
  const [every, setEvery] = useState<string>(msg("Never"));
  const [tested, setTested] = useState(false);
  const [formula, setFormula] = useState("Employees over 500 and country is United States");
  const move = (i: number, d: -1 | 1) => setTools((t) => { const n = [...t]; const j = i + d; if (j < 0 || j >= n.length) return t; [n[i], n[j]] = [n[j]!, n[i]!]; return n; });
  const send = it.kind === "send";
  const soon = it.dest === "soon";
  return (
    <Side title={tx(it.label)} sub={tx(it.line)} onClose={onClose}
      footer={send ? (soon ? <><Pay label={t("Add the column")} variant="secondary" onClick={() => onAdd(it, false)} /><span className="text-body-2-regular text-text-tertiary">{t("Rows wait here until {tool} is connected (coming soon)", { tool: tx(it.label) })}</span></> : <><Pay label={t("Send 10 to {value1}", { value1: it.label })} onClick={() => onAdd(it, true)} /><Pay label={t("Add without sending")} variant="secondary" onClick={() => onAdd(it, false)} /></>)
        : <><Pay label={t("Add and run 10")} price={it.price ? `$${(parseFloat(it.price.replace("$", "")) * 10).toFixed(2)}` : undefined} onClick={() => onAdd(it, true)} /><Pay label={t("Add without running")} variant="secondary" onClick={() => onAdd(it, false)} /><Quiet onClick={onBack}>{t("Back")}</Quiet></>}>
      <Grp title={t("Inputs")} action={<span className="text-body-2-regular text-text-tertiary">{t("Type / in a prompt to tag a column")}</span>}>
        {(it.kind === "people" ? ["Company", "Website"] : it.kind === "formula" ? ["Employees", "Country"] : ["Person", "Company", "Website"]).map((x) => <Rw key={x} label={tx(x)} value={<Select label={t("Input {x}", { x: x })} value={x} options={[...new Set([x, ...cols.map((c) => c.label)])]} onChange={() => {}} />} />)}
      </Grp>
      {it.kind === "formula" && <Grp title={t("In plain words")}><div className="py-2 pe-3"><Field label={t("Rule")} value={formula} onChange={setFormula} /><p className="px-1 pt-1 text-body-2-regular text-text-tertiary">{t("Becomes: Employees > 500 AND Country = \"United States\"")}</p></div></Grp>}
      {it.kind === "research" && <Grp title={t("Question")}><Rw label={t("Does this company have an in-house legal team? Cite the page.")} sub={t("Answers come with up to 3 sources and a confidence (high / medium / low)")} /></Grp>}
      {it.kind === "ai" && <Grp title={t("Outputs")}><Rw label={t("answer")} sub={t("Text")} /><Rw label={t("reason")} sub={t("Text")} /></Grp>}
      {it.kind === "lookup" && <Grp title={t("Match")}><Rw label={t("Table")} value={<Select label={t("Table")} value="Mid-size carriers" options={[msg("Mid-size carriers"), msg("Webinar leads Nov"), msg("Customers")]} onChange={() => {}} />} /><Rw label={t("Match on")} value={t("Website = Website")} /><Rw label={t("Bring back")} value={t("Owner")} /></Grp>}
      {it.kind === "write" && <Grp title={t("Write to")}><Rw label={t("Table")} value={t("Accounts (ABM)")} /><Rw label={t("When a row matches")} value={t("Update it")} /><Rw label={t("Otherwise")} value={t("Add a row")} /></Grp>}
      {it.kind === "people" && <Grp title={t("People to find")}><Rw label={t("Roles")} value={t("Head of Legal Ops, General Counsel")} /><Rw label={t("Per company")} value="2" /><Rw label={t("Goes to")} sub={t("A linked People table; each person links back to the company")} /></Grp>}
      {send && <Grp title={t("Connection")}><Rw label={tx(it.label)} value={it.dest === "connected" ? t("Connected") : it.dest === "key" ? t("Your key") : t("Coming soon")} sub={it.dest === "key" ? t("Connect your account once in Connections") : soon ? t("We'll tell you when it's ready") : undefined} /><Rw label={t("Fields")} value={t("Email, name, company, title, first line")} /></Grp>}
      {tools.length > 0 && (
        <Grp title={t("Tools, in order")} action={<span className="flex items-center gap-2 text-body-2-regular text-text-tertiary">{t("Automatic order")}<Toggle label={t("Automatic order")} on={auto} onChange={setAuto} /></span>}>
          {tools.map((item, i) => (
            <Rw key={item.tool} label={<span className="flex items-center gap-2">{!auto && <RiDraggable className="size-4 text-foreground-icon-tertiary" aria-hidden />}<span className="text-text-tertiary tabular-nums">{i + 1}</span>{item.tool}</span>} sub={t("{value1}% found here · {value2} a found", { value1: item.hit, value2: item.price })}>
              {!auto && <span className="flex"><button type="button" aria-label={t("Move {value1} up", { value1: item.tool })} onClick={() => move(i, -1)} className="flex size-9 cursor-pointer items-center justify-center rounded-lg hover:bg-background-secondary-hover"><RiArrowUpLine className="size-4" aria-hidden /></button><button type="button" aria-label={t("Move {value1} down", { value1: item.tool })} onClick={() => move(i, 1)} className="flex size-9 cursor-pointer items-center justify-center rounded-lg hover:bg-background-secondary-hover"><RiArrowDownLine className="size-4" aria-hidden /></button></span>}
              <Toggle label={t("Use {value1}", { value1: item.tool })} on={item.on} onChange={(v) => setTools((x) => x.map((y, j) => (j === i ? { ...y, on: v } : y)))} />
            </Rw>
          ))}
          {it.kind === "email" && <Rw label={t("Verify with MillionVerifier")} sub={t("Catch-alls are marked Risky and left out of sends")}><Toggle label={t("Verify")} on={verify} onChange={setVerify} /></Rw>}
          <Rw label={t("Region")} value={<Select label={t("Region")} value={region} options={[msg("United States"), msg("Europe"), msg("Everywhere")]} onChange={setRegion} />} />
        </Grp>
      )}
      <Grp title={t("When it runs")}>
        <OnlyIf cols={cols} />
        <Rw label={t("Run new rows automatically")} sub={t("Results already found are kept")}><Toggle label={t("Run new rows automatically")} on={onNew} onChange={setOnNew} /></Rw>
        <Rw label={t("Re-run")} value={<Select label={t("Re-run")} value={every} options={[msg("Never"), msg("Every 30 days"), msg("Every 90 days"), msg("When an input changes")]} onChange={setEvery} />} />
      </Grp>
      <Grp title="Test on row 3 · Ardent Capital">{tested ? <Rw label={it.kind === "email" ? "victor@ardentcap.com" : it.kind === "research" ? "Yes · 2 sources · high confidence" : it.kind === "formula" ? "No" : "Salesforce, Ironclad, Slack"} sub={tools[0] ? t("Found by {value1}", { value1: tools[0].tool }) : t("Your AI")} /> : <Rw label={t("Not tested yet")}><Pay label={t("Test on row 3")} variant="secondary" price={it.price} onClick={() => setTested(true)} /></Rw>}</Grp>
    </Side>
  );
}

/* ------------------------------------------------------------------ Cell */

export function CellPanel({ row, col, cell, onClose, onPatch, onAddColumn, onRun }: { row: TRow; col: TCol; cell: CellIn; onClose: () => void; onPatch: (p: { v?: string; locked?: boolean; comment?: string }) => void; onAddColumn: (label: string) => void; onRun: () => void }) {
  const c = asCell(cell);
  const [edit, setEdit] = useState(cellText(cell));
  const [note, setNote] = useState("");
  return (
    <Side title={col.label} sub={t("Row {value1}", { value1: row.id.replace(/\D/g, "") || row.id })} onClose={onClose}
      footer={<><Pay label={t("Re-run this cell")} price={col.price} onClick={onRun} /><Quiet onClick={() => onPatch({ locked: !c.locked })}><RiLockLine className="size-4" aria-hidden />{c.locked ? t("Unlock") : t("Lock")}</Quiet></>}>
      <Grp title={t("Value")}>
        <div className="flex flex-col gap-2 py-2 pe-3">
          <input aria-label={t("Type over the value")} value={edit} disabled={c.locked} onChange={(e) => setEdit(e.target.value)} className="h-10 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring disabled:opacity-60 max-lg:h-11" />
          {edit !== cellText(cell) && <div><Pay label={t("Save")} variant="secondary" onClick={() => onPatch({ v: edit })} /></div>}
          {c.locked && <p className="text-body-2-regular text-text-tertiary">{t("Locked: runs skip this cell")}</p>}
        </div>
      </Grp>
      <Grp title={t("Where it came from")}>
        <Rw label={t("Found by")} value={c.by ?? col.from ?? t("Typed")} />
        {c.cost && <Rw label={t("Cost")} value={c.cost} />}
        {c.error && <Rw label={t("Error")} sub={tx(c.error)} />}
      </Grp>
      {c.fields && <Grp title={t("Fields")}>{c.fields.map(([k, v]) => <Rw key={k} label={k} sub={v}><Quiet onClick={() => onAddColumn(k)}>{t("Add as column")}</Quiet></Rw>)}</Grp>}
      <Grp title={t("Earlier values")}>{c.history?.length ? c.history.map((h) => <Rw key={h.at + h.v} label={h.v} sub={`${h.at}${h.by ? ` · ${h.by}` : ""}`} />) : <Rw label={t("No earlier values")} />}</Grp>
      <Grp title={t("Comments")}>
        {(c.comments ?? []).map((m) => <Rw key={m.at + m.text} label={m.text} sub={`${m.who} · ${m.at}`} />)}
        <form className="flex items-center gap-2 py-2 pe-3" onSubmit={(e) => { e.preventDefault(); if (note.trim()) { onPatch({ comment: note }); setNote(""); } }}>
          <input aria-label={t("Add a comment")} placeholder={t("Add a comment, @ to mention")} value={note} onChange={(e) => setNote(e.target.value)} className="h-10 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11" />
          <Pay label={t("Comment")} variant="secondary" onClick={() => { if (note.trim()) { onPatch({ comment: note }); setNote(""); } }} />
        </form>
      </Grp>
    </Side>
  );
}

/* ------------------------------------------------------------------ Coverage */

export function CoveragePanel({ col, onClose, onFilter }: { col: TCol; onClose: () => void; onFilter: (tool: string) => void }) {
  const tools = col.tools ?? [];
  const total = tools.reduce((n, t) => n + t.found, 0);
  return (
    <Side title={t("Coverage · {value1}", { value1: col.label })} sub={t("{total} found by {value2} tools", { total: total, value2: tools.length })} onClose={onClose}>
      <Grp title={t("Found by")}>
        {tools.map((t) => (
          <Rw key={t.tool} label={t.tool} sub={<span className="flex items-center gap-2"><span className="block h-1 w-24 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-neutral-400" style={{ width: `${Math.round((t.found / Math.max(1, total)) * 100)}%` }} /></span>{Math.round((t.found / Math.max(1, total)) * 100)}%</span>} value={t.found} onClick={() => onFilter(t.tool)} />
        ))}
      </Grp>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Pick a tool to show only the rows it found.")}</p>
    </Side>
  );
}

/* ------------------------------------------------------------------ Filter, sort, columns */

export function FilterPanel({ cols, filters, setFilters, onClose }: { cols: TCol[]; filters: Filter[]; setFilters: (f: Filter[]) => void; onClose: () => void }) {
  const add = (join: "and" | "or") => setFilters([...filters, { col: cols[0]!.id, op: FILTER_OPS[filterKind(cols[0])][0]!, value: "", join }]);
  const set = (i: number, p: Partial<Filter>) => setFilters(filters.map((f, j) => (j === i ? { ...f, ...p } : f)));
  const field = "h-10 w-full min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
  return (
    <Side title={t("Filter")} sub={filters.length ? tn(filters.length, "{count} rule", "{count} rules") : t("Show only rows that match")} onClose={onClose}
      footer={<><Pay label={t("Add a rule")} variant="secondary" onClick={() => add("and")} />{filters.length > 0 && <Quiet onClick={() => add("or")}>{t("Add an “or” rule")}</Quiet>}{filters.length > 0 && <Quiet onClick={() => setFilters([])}>{t("Clear all")}</Quiet>}</>}>
      {filters.length === 0 && <p className="px-1 text-body-regular text-text-tertiary">{t("No rules yet.")}</p>}
      {filters.map((f, i) => {
        const col = cols.find((c) => c.id === f.col);
        const kind = filterKind(col);
        const ops = FILTER_OPS[kind];
        const needsValue = !/empty/.test(f.op);
        return (
          // Two lines, always: column + rule + remove, then the value at
          // full width, so what you type stays readable in a 380 px panel and on a phone.
          <div key={i} data-filter-rule className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
            {i > 0 && <div className="w-24"><Select label={t("And or or")} value={f.join} options={[msg("and"), msg("or")]} onChange={(v) => set(i, { join: v as "and" | "or" })} /></div>}
            <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)_auto] items-center gap-2">
              <select aria-label={t("Column")} value={f.col} onChange={(e) => { const c = cols.find((x) => x.id === e.target.value); const o = FILTER_OPS[filterKind(c)]; set(i, { col: e.target.value, op: o.includes(f.op) ? f.op : o[0]!, value: "" }); }} className={field}>
                {cols.map((c) => <option key={c.id} value={c.id}>{tx(c.label)}</option>)}
              </select>
              <select aria-label={t("Rule")} value={f.op} onChange={(e) => set(i, { op: e.target.value as FilterOp })} className={field}>
                {ops.map((o) => <option key={o} value={o}>{o === "=" ? t("equals") : o === ">" ? t("more than") : o === "<" ? t("less than") : o}</option>)}
              </select>
              <button type="button" aria-label={t("Remove rule")} onClick={() => setFilters(filters.filter((_, j) => j !== i))} className="flex size-10 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-secondary-hover max-lg:size-11"><RiDeleteBinLine className="size-4" aria-hidden /></button>
            </div>
            {needsValue && (kind === "pick" && col?.options?.length ? (
              <select aria-label={t("Value")} value={f.value} onChange={(e) => set(i, { value: e.target.value })} className={field}>
                <option value="">{t("Pick a value")}</option>
                {col.options.map((o) => <option key={o} value={o}>{tx(o)}</option>)}
              </select>
            ) : kind === "date" ? (
              // BoardUI's Date picker for date rules.
              <DatePicker aria-label={t("Value")} value={f.value ? safeDate(f.value) : null} onChange={(d) => set(i, { value: d ? d.toString() : "" })} className="w-full" />
            ) : (
              <input aria-label={t("Value")} value={f.value} onChange={(e) => set(i, { value: e.target.value })} type={kind === "number" ? "number" : "text"} inputMode={kind === "number" ? "decimal" : undefined} placeholder={kind === "number" ? t("A number") : t("Value")} className={field} />
            ))}
          </div>
        );
      })}
    </Side>
  );
}

export function SortPanel({ cols, sorts, setSorts, onClose }: { cols: TCol[]; sorts: Sort[]; setSorts: (s: Sort[]) => void; onClose: () => void }) {
  return (
    <Side title={t("Sort")} sub={t("First rule wins; the next ones break ties")} onClose={onClose}
      footer={<><Pay label={t("Add a sort")} variant="secondary" onClick={() => setSorts([...sorts, { col: cols.find((c) => !sorts.some((s) => s.col === c.id))?.id ?? cols[0]!.id, dir: "asc" }])} />{sorts.length > 0 && <Quiet onClick={() => setSorts([])}>{t("Clear all")}</Quiet>}</>}>
      {sorts.length === 0 && <p className="px-1 text-body-regular text-text-tertiary">{t("Rows keep the order they came in.")}</p>}
      {sorts.map((s, i) => (
        <div key={i} className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default p-3">
          <span className="text-body-2-regular text-text-tertiary tabular-nums">{i + 1}</span>
          <Select label={t("Column")} value={s.col} options={cols.map((c) => c.id)} onChange={(v) => setSorts(sorts.map((x, j) => (j === i ? { ...x, col: v } : x)))} />
          <Select label={t("Direction")} value={s.dir === "asc" ? "A → Z" : "Z → A"} options={[msg("A → Z"), msg("Z → A")]} onChange={(v) => setSorts(sorts.map((x, j) => (j === i ? { ...x, dir: v === "A → Z" ? "asc" : "desc" } : x)))} />
          <button type="button" aria-label={t("Remove sort")} onClick={() => setSorts(sorts.filter((_, j) => j !== i))} className="ms-auto flex size-9 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-secondary-hover"><RiDeleteBinLine className="size-4" aria-hidden /></button>
        </div>
      ))}
    </Side>
  );
}

export function ColumnsPanel({ cols, hidden, toggle, move, frozen, setFrozen, onClose }: { cols: TCol[]; hidden: Set<string>; toggle: (id: string) => void; move: (id: string, d: -1 | 1) => void; frozen: number; setFrozen: (n: number) => void; onClose: () => void }) {
  return (
    <Side title={t("Columns")} sub={t("{value1} of {value2} shown", { value1: cols.length - hidden.size, value2: cols.length })} onClose={onClose}>
      <Grp title={t("Order and visibility")}>
        {cols.map((c, i) => (
          <Rw key={c.id} label={<span className={cx(hidden.has(c.id) && "text-text-tertiary")}>{tx(c.label)}</span>} sub={c.from}>
            <button type="button" aria-label={t("Move {value1} up", { value1: c.label })} disabled={i === 0} onClick={() => move(c.id, -1)} className="flex size-9 cursor-pointer items-center justify-center rounded-lg hover:bg-background-secondary-hover disabled:opacity-30"><RiArrowUpLine className="size-4" aria-hidden /></button>
            <button type="button" aria-label={t("Move {value1} down", { value1: c.label })} disabled={i === cols.length - 1} onClick={() => move(c.id, 1)} className="flex size-9 cursor-pointer items-center justify-center rounded-lg hover:bg-background-secondary-hover disabled:opacity-30"><RiArrowDownLine className="size-4" aria-hidden /></button>
            <button type="button" aria-label={hidden.has(c.id) ? t("Show {value1}", { value1: c.label }) : t("Hide {value1}", { value1: c.label })} onClick={() => toggle(c.id)} className="flex size-9 cursor-pointer items-center justify-center rounded-lg hover:bg-background-secondary-hover">{hidden.has(c.id) ? <RiEyeOffLine className="size-4 text-foreground-icon-tertiary" aria-hidden /> : <RiEyeLine className="size-4" aria-hidden />}</button>
          </Rw>
        ))}
      </Grp>
      <Grp title={t("Layout")}><Rw label={t("Frozen columns")} value={<Select label={t("Frozen columns")} value={String(frozen)} options={["0", "1", "2", "3"]} onChange={(v) => setFrozen(Number(v))} />} /><Rw label={t("Row height")} value={<Select label={t("Row height")} value="Short" options={[msg("Short"), msg("Medium"), msg("Tall")]} onChange={() => {}} />} /></Grp>
    </Side>
  );
}

/* ------------------------------------------------------------------ Runs, settings, duplicates, copy, rows in, keys */

export function RunsPanel({ onClose }: { onClose: () => void }) {
  const runs: [string, string, string][] = [["Today 10:42", "Work email · 212 of 412 · running", "$3.10 so far"], ["Dec 5 16:10", "Tech stack · 412 rows · 371 found", "$14.84"], ["Dec 5 15:58", "Tech stack · 10 rows · 9 found", "$0.40"], ["Dec 4 09:30", "Fit · 412 rows", "$0.21"], ["Dec 3 11:05", "Imported 412 rows", "—"]];
  return <Side title={t("Runs")} sub={t("Every run with what it did and what it cost")} onClose={onClose}><Grp>{runs.map(([w, what, c]) => <Rw key={w} label={what} sub={tx(w)} value={c} />)}</Grp></Side>;
}

export function SettingsPanel({ name, onClose }: { name: string; onClose: () => void }) {
  const [n, setN] = useState(name);
  const [auto, setAuto] = useState(false);
  return (
    <Side title={t("Table settings")} onClose={onClose} footer={<Pay label={t("Save")} variant="secondary" onClick={onClose} />}>
      <Field label={t("Name")} value={n} onChange={setN} />
      <Grp>
        <Rw label={t("Folder")} value={<Select label={t("Folder")} value="Legal ops" options={[msg("Legal ops"), msg("Inbound"), msg("No folder")]} onChange={() => {}} />} />
        <Rw label={t("Duplicates are")} value={<Select label={t("Duplicate rule")} value="Same email" options={[msg("Same email"), msg("Same LinkedIn"), msg("Same person at the same company"), msg("Same website")]} onChange={() => {}} />} />
        <Rw label={t("Skip rows already in this table")} sub={t("When rows come in from a source or an import")}><Toggle label={t("Skip rows already here")} on /></Rw>
        <Rw label={t("Run new rows automatically")}><Toggle label={t("Run new rows automatically")} on={auto} onChange={setAuto} /></Rw>
        <Rw label={t("Table schedule")} value={<Select label={t("Table schedule")} value="Never" options={[msg("Never"), msg("Daily 8:00"), msg("Mondays 8:00"), msg("Every 30 days")]} onChange={() => {}} />} />
      </Grp>
    </Side>
  );
}

export function DedupePanel({ rows, keyCol, label, onClose, onApply }: { rows: TRow[]; keyCol: string; label: (r: TRow) => string; onClose: () => void; onApply: (ids: string[]) => void }) {
  const seen = new Map<string, TRow[]>();
  for (const r of rows) { const k = (asCell(r.cells[keyCol]).v ?? "").toLowerCase(); if (!k) continue; seen.set(k, [...(seen.get(k) ?? []), r]); }
  const groups = [...seen.values()].filter((g) => g.length > 1);
  const drop = groups.flatMap((g) => g.slice(1).map((r) => r.id));
  return (
    <Side title={t("Remove duplicates")} sub={groups.length ? t("{groups} · {rows} would go", { groups: tn(groups.length, "{count} group", "{count} groups"), rows: tn(drop.length, "{count} row", "{count} rows") }) : t("No duplicates on this rule")} onClose={onClose}
      footer={drop.length > 0 ? <Pay label={tn(drop.length, "Remove {count} duplicate", "Remove {count} duplicates")} onClick={() => onApply(drop)} /> : undefined}>
      <Rw label={t("Same")} value={keyCol} />
      {groups.map((g, i) => <Grp key={i} title={cellText(g[0]!.cells[keyCol])}>{g.map((r, j) => <Rw key={r.id} label={label(r)} value={j === 0 ? t("Keep") : t("Remove")} />)}</Grp>)}
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("The kept row is the oldest; empty cells are filled from the others. Undo brings them back.")}</p>
    </Side>
  );
}

export function CopyPanel({ onClose, onStart }: { onClose: () => void; onStart: () => void }) {
  return (
    <Side title={t("Try on a copy")} sub={t("Change columns and runs on a copy; apply when it looks right")} onClose={onClose} footer={<Pay label={t("Make a copy")} onClick={onStart} />}>
      <Grp><Rw label={t("What's copied")} sub={t("Rows, columns, views. Nothing gets sent from the copy.")} /><Rw label={t("Runs on the copy")} sub={t("Cost the same as on the table; you see each price first")} /><Rw label={t("Apply")} sub={t("Copies the new columns and values back, then deletes the copy")} /></Grp>
    </Side>
  );
}

export function RowsInPanel({ sources, onClose }: { sources: { name: string; when: string; price?: string; on: boolean }[]; onClose: () => void }) {
  const [on, setOn] = useState(sources.map((s) => s.on));
  const [copied, setCopied] = useState(false);
  const hook = "https://in.example.com/r/fw-legal-q1-7k2m";
  const ALL = [msg("Google Maps · a business type in cities"), msg("Companies hiring · roles"), msg("A CRM list (HubSpot)"), msg("LinkedIn post engagers"), msg("HeyReach list (your key)"), msg("Luma event guests (your key)"), msg("Apify actor (your key)")];
  return (
    <Side title={t("Rows in")} sub={t("Where new rows come from")} onClose={onClose}>
      <Grp title={t("Webhook")}><Rw label={<code className="text-body-2-regular break-all">{hook}</code>}><Quiet onClick={() => { void navigator.clipboard?.writeText(hook).then(() => { setCopied(true); setTimeout(() => setCopied(false), 2000 /* ui-timer: "Copied" resets */); }, () => {}); }}>{copied ? t("Copied") : t("Copy")}</Quiet></Rw></Grp>
      <Grp title={t("Scheduled sources")}>{sources.map((s, i) => <Rw key={s.name} label={s.name} sub={tx(s.when)}><Toggle label={t("Run {value1}", { value1: s.name })} on={on[i]!} onChange={(v) => setOn(on.map((x, j) => (j === i ? v : x)))} /></Rw>)}</Grp>
      <Grp title={t("Add a source")}>{ALL.map((a) => <Rw key={a} label={tx(a)} value={/CRM/.test(a) ? t("Coming soon") : undefined} />)}</Grp>
    </Side>
  );
}

export function KeysPanel({ onClose }: { onClose: () => void }) {
  const keys: [string, string][] = [["N", msg("New row")], ["⌘ Z / ⌘ ⇧ Z", msg("Undo / redo")], ["/", msg("Find in this table")], ["⌘ A", msg("Select all rows")], ["Delete", msg("Archive selected rows")], ["Enter", msg("Open the selected cell")], ["Esc", msg("Close the side panel")], ["?", msg("These shortcuts")]];
  return <Side title={t("Keyboard shortcuts")} onClose={onClose}><Grp>{keys.map(([k, w]) => <Rw key={k} label={tx(w)} value={<kbd className="rounded-md bg-background-primary-default px-1.5 py-0.5 text-body-2-medium text-text-secondary ring-1 ring-inset ring-border-button-default">{k}</kbd>} />)}</Grp></Side>;
}


/** "Only run if" in plain words: a sentence you build — column · condition · value — read back as one line. */
function OnlyIf({ cols, initial }: { cols: TCol[]; initial?: { col: string; op: string; value: string } }) {
  const first = cols.find((c) => /fit/i.test(c.label)) ?? cols[0];
  const [on, setOn] = useState(true);
  const [col, setCol] = useState(initial?.col ?? first?.id ?? "");
  const [op, setOp] = useState(initial?.op ?? "is");
  const [value, setValue] = useState(initial?.value ?? "Keep");
  const c = cols.find((x) => x.id === col);
  const field = "h-10 min-w-0 rounded-xl bg-background-primary-default px-2.5 text-body-regular text-text-primary outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
  const needs = !/empty/.test(op);
  return (
    <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
      <span className="flex items-center gap-2"><span className="flex-1 text-body-regular text-text-primary">{t("Only run if")}</span><Toggle label={t("Only run if")} on={on} onChange={setOn} /></span>
      {on && <>
        <div className="grid grid-cols-[minmax(0,1.2fr)_minmax(0,1fr)] gap-2">
          <select aria-label={t("Column")} value={col} onChange={(e) => setCol(e.target.value)} className={field}>{cols.map((x) => <option key={x.id} value={x.id}>{x.label}</option>)}</select>
          <select aria-label={t("Condition")} value={op} onChange={(e) => setOp(e.target.value)} className={field}>{[msg("is"), msg("is not"), msg("contains"), msg("is empty"), msg("is not empty")].map((o) => <option key={o} value={o}>{tx(o)}</option>)}</select>
        </div>
        {needs && (c?.options?.length
          ? <select aria-label={t("Value")} value={value} onChange={(e) => setValue(e.target.value)} className={field}>{c.options.map((o) => <option key={o} value={o}>{tx(o)}</option>)}</select>
          : <input aria-label={t("Value")} value={value} onChange={(e) => setValue(e.target.value)} placeholder={t("Value")} className={field} />)}
        <p className="text-body-2-regular text-text-tertiary">{needs && value ? t("Runs on a row only when {column} {condition} “{value}”. Other rows are skipped and not charged.", { column: c?.label ?? t("the column"), condition: tx(op), value }) : t("Runs on a row only when {column} {condition}. Other rows are skipped and not charged.", { column: c?.label ?? t("the column"), condition: tx(op) })}</p>
      </>}
    </div>
  );
}

const safeDate = (v: string) => { try { return parseDate(v); } catch { return null; } };
