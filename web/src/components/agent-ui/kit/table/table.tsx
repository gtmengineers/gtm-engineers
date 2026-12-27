"use client";
import { t, tx, tn } from "@/lib/i18n";

// The shared Clay-style table. Outbound lists and ABM accounts
// both render it full screen ("Open table": chat folds to a rail). Top bar: name · Saved · undo/redo · rows; Find,
// Filter, Sort, Columns, Run ▾ (priced), Add ▾ (rows, then a column), ⋯. View tabs (4, rest under More); linked tables at the bottom.
// Grid: frozen select / # / first column, header icon + fill bar + ▶ on hover + menu, cells that say their state,
// click a cell for its side panel, # opens the record. Bulk bar with one priced primary. Phones: row cards, Keep/Skip.
// Demo state only: everything changes in place with undo.
import {
  RiAddLine, RiArchiveLine, RiArrowDownSLine, RiArrowGoBackLine, RiArrowGoForwardLine, RiCheckboxCircleFill, RiDatabase2Line, RiDraggable,
  RiFilter3Line, RiFlashlightLine, RiHashtag, RiKeyboardLine, RiLayoutColumnLine, RiLinksLine, RiLockLine, RiMailLine,
  RiMore2Fill, RiPhoneLine, RiPlayFill, RiPlayLine, RiSearchLine, RiSendPlaneLine, RiSortDesc, RiSparkling2Line, RiCalendarLine,
  RiCheckboxLine, RiListCheck, RiText, RiUser3Line, RiAttachmentLine, RiFunctions, RiBrushLine, RiGlobalLine, RiGroupLine, RiBarChartLine,
} from "@remixicon/react";
import { useEffect, useMemo, useRef, useState, type ComponentType } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { runAction } from "@/lib/data/hooks";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Dropdown, DropdownDivider, DropdownItem, DropdownPopover, DropdownTrigger } from "@/components/agent-ui/base/dropdown/dropdown";
import { hintFor } from "../hint";
import { Logo } from "../logo";
import { AddMany } from "../patterns/add-many";
import { downloadCsv } from "../patterns/csv";
import { ContextMenu, ContextMenuItem, ContextMenuSeparator, ContextMenuTrigger } from "@/components/agent-ui/base/context-menu/context-menu";
import { Pagination } from "@/components/agent-ui/base/pagination/pagination";
import { cx } from "@/components/agent-ui/utils/cx";
import { Dialog, tabIndexFor, tabKeys } from "../a11y";
import { Pay, Quiet, Side } from "./bits";
import { catalogItem, type CatalogItem } from "./catalog";
import { CatalogPanel, CellPanel, ColumnsPanel, CopyPanel, CoveragePanel, DedupePanel, FilterPanel, KeysPanel, RowsInPanel, RunsPanel, SettingsPanel, SetupPanel, SortPanel, type Filter, type Sort } from "./panels";
import { asCell, cellText, STATE_WORDS, type CellIn, type ColKind, type TableSpec, type TCol, type TRow } from "./types";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
const ICON: Record<ColKind, Icon> = {
  text: RiText, number: RiHashtag, date: RiCalendarLine, url: RiLinksLine, checkbox: RiCheckboxLine, pick: RiListCheck, person: RiUser3Line, file: RiAttachmentLine,
  email: RiMailLine, phone: RiPhoneLine, ai: RiSparkling2Line, research: RiGlobalLine, data: RiDatabase2Line, formula: RiFunctions, lookup: RiLinksLine, write: RiLinksLine,
  send: RiSendPlaneLine, signal: RiFlashlightLine, score: RiBarChartLine, people: RiGroupLine, clean: RiBrushLine,
};

type Snap = { rows: TRow[]; cols: TCol[] };

function matches(r: TRow, f: Filter): boolean {
  const t = cellText(r.cells[f.col]).toLowerCase(); const v = f.value.toLowerCase();
  if (f.op === "is empty") return !t;
  if (f.op === "is not empty") return !!t;
  if (!v) return true; // a rule still being typed doesn't hide everything
  const num = (x: string) => parseFloat(x.replace(/[^0-9.-]/g, ""));
  const day = (x: string) => { const d = Date.parse(x); return Number.isNaN(d) ? NaN : Math.floor(d / 86_400_000); };
  switch (f.op) {
    case "contains": return t.includes(v);
    case "is": return t === v;
    case "is not": return t !== v;
    case "=": return num(t) === num(v);
    case ">": return num(t) > num(v);
    case "<": return num(t) < num(v);
    case "on": return day(t) === day(v);
    case "before": return day(t) < day(v);
    case "after": return day(t) > day(v);
  }
  return true;
}

export function ClayTable({ spec }: { spec: TableSpec }) {
  const [rows, setRows] = useState<TRow[]>(spec.rows);
  const [cols, setCols] = useState<TCol[]>(spec.columns);
  const [past, setPast] = useState<Snap[]>([]);
  const [future, setFuture] = useState<Snap[]>([]);
  const [hidden, setHidden] = useState<Set<string>>(new Set());
  const [frozen, setFrozen] = useState(1);
  const [filters, setFilters] = useState<Filter[]>([]);
  const [sorts, setSorts] = useState<Sort[]>([]);
  const [view, setView] = useState(spec.views[0]?.id ?? "all");
  const [q, setQ] = useState("");
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [panel, setPanel] = useState<string | null>(spec.initialPanel ?? null);
  const [kept, setKept] = useState<Record<string, "Keep" | "Skip">>(() => Object.fromEntries(spec.rows.filter((r) => r.kept).map((r) => [r.id, r.kept!])));
  const [copy, setCopy] = useState<"off" | "on" | "applied">(spec.initialSandbox ? "on" : "off");
  const [note, setNote] = useState<string>();
  // A status note is a moment ("Running this row", "Undone"), never a resting label: it goes back to "Saved".
  useEffect(() => { if (!note) return; const t = window.setTimeout(() => setNote(undefined), 4000); return () => window.clearTimeout(t); }, [note]); // ui-timer: a status note fades back to "Saved"
  // Deleting a column other columns use asks first: the dialog lists them, "Delete both" or "Cancel".
  const [blocked, setBlocked] = useState<{ col: TCol; deps: TCol[] } | null>(null);
  const [ctxRow, setCtxRow] = useState<TRow | null>(null);
  const [page, setPage] = useState(1);
  const [running, setRunning] = useState(spec.running);
  const [drag, setDrag] = useState<string | null>(null);
  const findRef = useRef<HTMLInputElement>(null);
  const [n1, nN] = spec.noun ?? ["row", "rows"];

  // A saved table (spec.saveAs): every change is written to the data side ("table.save": changed rows, removed rows,
  // columns, Keep/Skip), so it's there for everyone and after a reload. Undo saves the undone state the same way.
  const save = (next: { rows?: TRow[]; cols?: TCol[]; kept?: Record<string, "Keep" | "Skip"> }) => {
    if (!spec.saveAs) return;
    const was = new Map(rows.map((r) => [r.id, JSON.stringify(r)]));
    const changed = next.rows?.filter((r) => was.get(r.id) !== JSON.stringify(r));
    const removed = next.rows ? rows.filter((r) => !next.rows!.some((x) => x.id === r.id)).map((r) => r.id) : undefined;
    void runAction("table.save", { table: spec.saveAs, ...(changed?.length ? { rows: changed } : {}), ...(removed?.length ? { removed } : {}), ...(next.cols && JSON.stringify(next.cols) !== JSON.stringify(cols) ? { cols: next.cols } : {}), ...(next.kept ? { kept: next.kept } : {}) });
  };
  // A list kept on the data side by its key column (Add many with onRemove: tracked keywords, AI prompts): rows that
  // leave (archived or gone) are removed there; Undo/Redo put back or take away what changed.
  const listSync = (to: TRow[], both: boolean) => {
    const am = spec.addMany; if (!am?.onRemove) return;
    const live = (rs: TRow[]) => new Set(rs.filter((r) => !r.archived).map((r) => cellText(r.cells[am.column]).trim()).filter(Boolean));
    const was = live(rows), now = live(to);
    const gone = [...was].filter((v) => !now.has(v)), back = [...now].filter((v) => !was.has(v));
    if (gone.length) void am.onRemove(gone);
    if (both && back.length) void am.onAdd?.(back);
  };
  const commit = (next: Partial<Snap>, msg?: string) => {
    setPast((p) => [...p.slice(-30), { rows, cols }]); setFuture([]);
    if (next.rows) { listSync(next.rows, false); setRows(next.rows); } if (next.cols) setCols(next.cols);
    if (msg) setNote(msg);
    save(next);
  };
  const keep = (ids: string[], v: "Keep" | "Skip") => { const k = Object.fromEntries(ids.map((id) => [id, v])); setKept((x) => ({ ...x, ...k })); save({ kept: k }); };
  const undo = () => { const last = past.at(-1); if (!last) return; setFuture((f) => [{ rows, cols }, ...f]); setPast((p) => p.slice(0, -1)); listSync(last.rows, true); setRows(last.rows); setCols(last.cols); setNote(t("Undone")); save(last); };
  const redo = () => { const nxt = future[0]; if (!nxt) return; setPast((p) => [...p, { rows, cols }]); setFuture((f) => f.slice(1)); listSync(nxt.rows, true); setRows(nxt.rows); setCols(nxt.cols); setNote(t("Redone")); save(nxt); };
  const addRows = (n: number) => commit({ rows: [...rows, ...Array.from({ length: n }, (_, i) => ({ id: `new${Date.now()}${i}`, cells: {} }))] }, tn(n, "Added {count} {noun}", "Added {count} {noun}", { noun: tx(n === 1 ? n1 : nN) }));
  const archive = (ids: string[]) => { const am = spec.addMany; commit({ rows: rows.map((r) => (ids.includes(r.id) ? { ...r, archived: true } : r)) }, am?.onRemove ? tn(ids.length, "Removed {count} {noun} · Undo puts it back", "Removed {count} {noun} · Undo puts them back", { noun: tx(ids.length === 1 ? am.noun[0] : am.noun[1]) }) : t("Archived {value1} · kept 30 days", { value1: ids.length })); setSel(new Set()); };
  const patchCell = (rowId: string, colId: string, p: { v?: string; locked?: boolean; comment?: string }) => commit({
    rows: rows.map((r) => {
      if (r.id !== rowId) return r;
      const c = asCell(r.cells[colId]);
      const next = { ...c, ...(p.v !== undefined ? { v: p.v, state: undefined, by: "Typed by Sarah", history: [{ v: c.v ?? "", at: "Just now", by: c.by }, ...(c.history ?? [])] } : {}), ...(p.locked !== undefined ? { locked: p.locked } : {}), ...(p.comment ? { comments: [...(c.comments ?? []), { who: "Sarah", text: p.comment, at: "Just now" }] } : {}) };
      return { ...r, cells: { ...r.cells, [colId]: next } };
    }),
  }, p.v !== undefined ? t("Saved · the old value is in Earlier values") : p.locked !== undefined ? (p.locked ? t("Locked") : t("Unlocked")) : t("Comment added"));
  const addCol = (it: CatalogItem, run: boolean) => {
    const id = `${it.id}-${cols.length}`;
    const col: TCol = { id, label: it.label, kind: it.kind, width: 200, from: it.tools ? tn(it.tools.length, "Waterfall · {count} tool", "Waterfall · {count} tools") : it.kind === "send" ? it.label : it.kind === "ai" ? t("Your AI") : it.tab === "Typed" ? t("Typed") : it.label, price: it.price, tools: it.tools?.map((item) => ({ tool: item.tool, found: Math.round(item.hit / 2) })), dest: it.dest ? { name: it.label, state: it.dest } : undefined };
    commit({
      cols: [...cols, col],
      rows: rows.map((r, i) => ({ ...r, cells: { ...r.cells, [id]: it.tab === "Typed" ? undefined : it.kind === "send" ? (it.dest === "soon" ? { state: "queued" as const } : run && i < 10 ? { v: "Sent", by: it.label } : { state: "notrun" as const }) : run && i < 10 ? { state: "finding" as const } : { state: "notrun" as const } } })),
    }, run ? t("Added {value1} · running on 10", { value1: it.label }) : t("Added {value1}", { value1: it.label }));
    setPanel(null);
  };
  const runRow = (r: TRow) => commit({ rows: rows.map((x) => (x.id === r.id ? { ...x, cells: Object.fromEntries(Object.entries(x.cells).map(([k, c]) => [k, asCell(c).state === "notrun" || asCell(c).state === "error" ? { state: "finding" as const } : c])) } : x)) }, t("Running this row"));
  const runCol = (c: TCol) => { commit({ rows: rows.map((x) => ({ ...x, cells: { ...x.cells, [c.id]: asCell(x.cells[c.id]).v || asCell(x.cells[c.id]).locked ? x.cells[c.id] : { state: "finding" as const } } })) }, t("Running {value1} on empty rows", { value1: c.label })); setRunning(t("Running {value1}", { value1: c.label })); };

  // Keyboard: N new row, ⌘Z / ⌘⇧Z, / find, ⌘A select, Delete archive, ? shortcuts, Esc closes the panel.
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t?.closest("input, textarea, select, [contenteditable='true']")) { if (e.key === "Escape") (t as HTMLElement).blur(); return; }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") { e.preventDefault(); if (e.shiftKey) redo(); else undo(); return; }
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "a") { e.preventDefault(); setSel(new Set(shown.map((r) => r.id))); return; }
      if (e.key === "n" || e.key === "N") { e.preventDefault(); addRows(1); }
      else if (e.key === "/") { e.preventDefault(); findRef.current?.focus(); }
      else if (e.key === "?") setPanel("keys");
      else if (e.key === "Escape" && panel) { e.preventDefault(); setPanel(null); }
      else if ((e.key === "Delete" || e.key === "Backspace") && sel.size) archive([...sel]);
    };
    window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k);
  }); // eslint-disable-line react-hooks/exhaustive-deps

  const viewDef = spec.views.find((v) => v.id === view);
  const shown = useMemo(() => {
    let r = rows.filter((x) => !x.archived);
    if (viewDef?.test) r = r.filter(viewDef.test);
    if (q) r = r.filter((x) => Object.values(x.cells).some((c) => cellText(c).toLowerCase().includes(q.toLowerCase())));
    if (filters.length) r = r.filter((x) => filters.reduce((ok, f, i) => (i === 0 ? matches(x, f) : f.join === "and" ? ok && matches(x, f) : ok || matches(x, f)), true));
    if (sorts.length) r = [...r].sort((a, b) => { for (const s of sorts) { const x = cellText(a.cells[s.col]), y = cellText(b.cells[s.col]); const nx = parseFloat(x.replace(/[^\d.-]/g, "")), ny = parseFloat(y.replace(/[^\d.-]/g, "")); const c = !isNaN(nx) && !isNaN(ny) ? nx - ny : x.localeCompare(y); if (c) return s.dir === "asc" ? c : -c; } return 0; });
    return r;
  }, [rows, viewDef, q, filters, sorts]);
  // In a narrow panel the table stays a compact table: only the columns marked for the panel (else the
  // first four), 36px rows, no # column. Row cards are for real phone widths only (<640px viewport).
  const rootRef = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => { const el = rootRef.current; if (!el) return; const ro = new ResizeObserver(([e]) => setWidth(e!.contentRect.width)); ro.observe(el); return () => ro.disconnect(); }, []);
  const narrow = width > 0 && width < 720;
  const allVisible = cols.filter((c) => !hidden.has(c.id));
  const visible = narrow ? (allVisible.some((c) => c.panel) ? allVisible.filter((c) => c.panel) : allVisible.slice(0, 4)) : allVisible;
  const lead = narrow ? 0 : 88;
  // Narrow: the first column takes what's left, the rest fit their label (no type icons), fixed layout.
  // Numbers fit their label; words (a company, a status) keep room for their content.
  const slim = (c: TCol) => (c.num ? Math.max(60, Math.min(120, c.label.length * 8 + 24)) : Math.max(110, Math.min(150, c.width ?? 150)));
  const colW = (c: TCol, ci: number) => (narrow ? (ci === 0 ? Math.max(150, width - 2 - visible.slice(1).reduce((n, x) => n + slim(x), 0)) : slim(c)) : c.width ?? 180);
  // not-a-count: rows added in this session on top of the endpoint total; blank rows nobody has typed in yet don't count
  // ("Add 10 prompts" made the chat's table say 16 prompts while the list said 6, 14 Dec).
  const blankNew = rows.filter((r) => r.id.startsWith("new") && Object.values(r.cells).every((v) => !cellText(v))).length;
  const total = spec.total + (rows.length - spec.rows.length) - blankNew;
  const big = total > rows.length; // not-a-count: whether the endpoint holds more than is loaded
  // Share (⋯ › Share, or typed "share this table" while this table is on screen): a read-only link, copied.
  const share = () => { void navigator.clipboard?.writeText(`${window.location.origin}/share/${spec.name.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`).catch(() => {}); setNote(t("Read-only link copied")); };
  const shareRef = useRef(share); shareRef.current = share;
  useEffect(() => {
    const f = (e: Event) => { const el = rootRef.current; const r = el?.getBoundingClientRect(); if (!r || !r.width || (e as CustomEvent<{ done?: boolean }>).detail?.done) return; (e as CustomEvent<{ done?: boolean }>).detail.done = true; shareRef.current(); };
    window.addEventListener("table:share", f); return () => window.removeEventListener("table:share", f);
  }, []);
  const loadedRows = rows.length; // not-a-count: rows loaded here, for the column fill bars
  // Big lists page by 50 (BoardUI's Pagination); a filter or view change goes back to page 1.
  // A page is 50 rows unless the spec asks for a longer one (a list loaded by cursor); never unlimited.
  const PAGE = Math.min(spec.pageSize ?? 50, 1000);
  const pages = Math.max(1, Math.ceil(shown.length / PAGE));
  const paged = shown.length > PAGE ? shown.slice((Math.min(page, pages) - 1) * PAGE, Math.min(page, pages) * PAGE) : shown;
  // Virtualised rows: a page longer than 60 rows draws only what's on screen (plus a few), with
  // spacer rows above and below, so a 22,000-row list loaded page by page stays smooth. Up to 60 rows draw as before.
  const gridRef = useRef<HTMLDivElement>(null);
  const VIRTUAL_FROM = 60;
  const rowH = narrow ? 36 : 40;
  // eslint-disable-next-line react/incompatible-library -- TanStack Virtual: React Compiler skips this hook, which is what it needs
  const virtualizer = useVirtualizer({ count: paged.length, getScrollElement: () => gridRef.current, estimateSize: () => rowH, overscan: 8, enabled: paged.length > VIRTUAL_FROM });
  const vItems = virtualizer.getVirtualItems();
  const virt = paged.length > VIRTUAL_FROM && vItems.length ? { items: vItems.map((v) => v.index), top: vItems[0]!.start, bottom: virtualizer.getTotalSize() - vItems[vItems.length - 1]!.end } : null;
  useEffect(() => { setPage(1); }, [shown.length]);
  const selected = shown.filter((r) => sel.has(r.id));
  const allOn = shown.length > 0 && shown.every((r) => sel.has(r.id));
  const [pk, pa, pb] = (panel ?? "").split(":");
  const panelCol = cols.find((c) => c.id === (pk === "cell" ? pb : pa));
  const panelRow = rows.find((r) => r.id === pa);
  const tabs = spec.views.slice(0, 4), moreTabs = spec.views.slice(4);
  const count = (v: (typeof spec.views)[number]) => (v.test ? rows.filter((r) => !r.archived && v.test!(r)).length : total); // not-a-count: a view tab counts what is loaded (the table pattern)
  const tab = (on: boolean) => cx("flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-3 text-body-medium whitespace-nowrap outline-none max-lg:h-11", on ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover");
  const run = spec.runPrices;

  return (
    <div ref={rootRef} className={cx("@container relative flex w-full min-w-0 flex-col overflow-hidden rounded-2xl bg-background-primary-default shadow-xs ring-1 ring-inset ring-black/5", spec.fit ? "" : "h-full lg:min-h-[560px] max-lg:min-h-[70dvh]")}>
      {/* Top bar */}
      <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-2 border-b border-border-table px-3 py-2.5">
        <span className="flex min-w-0 items-baseline gap-2"><span className="truncate text-body-medium text-text-primary">{spec.name}{copy === "on" && t(" (copy)")}</span><span className="shrink-0 text-body-2-regular text-text-tertiary">{note ?? t("Saved")}</span></span>
        <span className="flex items-center"><IconBtn icon={RiArrowGoBackLine} label={t("Undo (⌘Z)")} onClick={undo} disabled={!past.length} /><IconBtn icon={RiArrowGoForwardLine} label={t("Redo (⌘⇧Z)")} onClick={redo} disabled={!future.length} /></span>
        <span className="text-body-2-regular text-text-tertiary tabular-nums">{total.toLocaleString("en-US")} {tx(nN)}</span>
        <div className="ms-auto flex flex-wrap items-center gap-1">
          <label className="flex h-9 items-center gap-1.5 rounded-full bg-background-secondary-default px-3 max-lg:h-11"><RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden /><input ref={findRef} aria-label={t("Find in this table")} placeholder={t("Find")} value={q} onChange={(e) => setQ(e.target.value)} className="w-24 bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" /></label>
          <ToolBtn icon={RiFilter3Line} label={filters.length ? t("Filter · {value1}", { value1: filters.length }) : t("Filter")} on={pk === "filter"} onClick={() => setPanel(pk === "filter" ? null : "filter")} />
          <ToolBtn icon={RiSortDesc} label={sorts.length ? t("Sort · {value1}", { value1: sorts.length }) : t("Sort")} on={pk === "sort"} onClick={() => setPanel(pk === "sort" ? null : "sort")} />
          <ToolBtn icon={RiLayoutColumnLine} label={hidden.size ? t("Columns · {value1} hidden", { value1: hidden.size }) : t("Columns")} on={pk === "columns"} onClick={() => setPanel(pk === "columns" ? null : "columns")} />
          {run && (
            <Dropdown>
              <DropdownTrigger className="flex h-9 cursor-pointer items-center gap-1 rounded-full bg-background-primary-default px-3 text-body-medium text-text-primary shadow-xs ring-1 ring-inset ring-border-button-default hover:bg-background-primary-hover max-lg:h-11"><RiPlayLine className="size-4" aria-hidden />{t("Run")}<RiArrowDownSLine className="size-4" aria-hidden /></DropdownTrigger>
              <DropdownPopover aria-label={t("Run")} placement="bottom end" className="w-72">
                <DropdownItem onSelect={() => { setRunning(t("Running {value1} empty cells", { value1: run.emptyRows })); setNote(t("Running")); }}><MenuPrice label={t("Run empty cells · {value1} {nN}", { value1: run.emptyRows, nN: nN })} price={run.empty} /></DropdownItem>
                <DropdownItem onSelect={() => setRunning(t("Running the first 10"))}><MenuPrice label={t("Run the first 10")} price={run.ten} /></DropdownItem>
                <DropdownItem onSelect={() => setRunning(t("Running all {value1}", { value1: total.toLocaleString("en-US") }))}><MenuPrice label={t("Run all {value1}", { value1: total.toLocaleString("en-US") })} price={run.all} /></DropdownItem>
                <DropdownDivider />
                <DropdownItem onSelect={() => setPanel("settings")}>{t("Run new rows automatically…")}</DropdownItem>
                <DropdownItem onSelect={() => setPanel("settings")}>{t("Schedule…")}</DropdownItem>
              </DropdownPopover>
            </Dropdown>
          )}
          {/* One "+ Add" on every table (rows first); a column is added from the menu or the last header's +. */}
          <Dropdown>
            <DropdownTrigger className="flex h-9 cursor-pointer items-center gap-1.5 rounded-full bg-linear-to-b from-accent-500 to-accent-600 px-3 text-body-medium text-white max-lg:h-11"><RiAddLine className="size-4" aria-hidden />{t("Add")}<RiArrowDownSLine className="size-4" aria-hidden /></DropdownTrigger>
            <DropdownPopover aria-label={t("Add")} placement="bottom end" className="w-56">
              {spec.addMany ? <DropdownItem onSelect={() => setPanel("addmany")}>{t("Add {noun}", { noun: tx(spec.addMany.noun[1]) })}</DropdownItem> : <DropdownItem onSelect={() => addRows(1)}>{t("New {noun}", { noun: tx(n1) })}</DropdownItem>}
              <DropdownItem onSelect={() => setPanel("catalog")}>{t("Add a column")}</DropdownItem>
            </DropdownPopover>
          </Dropdown>
          <Dropdown>
            <DropdownTrigger aria-label={t("More for this table")} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover max-lg:size-11"><RiMore2Fill className="size-4" aria-hidden /></DropdownTrigger>
            <DropdownPopover aria-label={t("Table")} placement="bottom end" className="w-60">
              <DropdownItem onSelect={() => { downloadCsv(spec.name, visible, shown); setNote(t("Downloaded {value1} {nN} as CSV", { value1: shown.length, nN: nN })); }}>{t("Export CSV")}</DropdownItem>
              <DropdownItem onSelect={share}>{t("Share")}</DropdownItem>
              <DropdownItem onSelect={() => setNote(t("Saved as a template"))}>{t("Save as template")}</DropdownItem>
              <DropdownItem onSelect={() => setPanel("rowsin")}>{t("Rows in")}</DropdownItem>
              <DropdownItem onSelect={() => setPanel("dedupe")}>{t("Remove duplicates")}</DropdownItem>
              <DropdownItem onSelect={() => setPanel("copy")}>{t("Try on a copy")}</DropdownItem>
              <DropdownItem onSelect={() => setPanel("runs")}>{t("Runs")}</DropdownItem>
              <DropdownItem onSelect={() => setPanel("settings")}>{t("Settings")}</DropdownItem>
              <DropdownItem onSelect={() => setPanel("keys")}>{t("Keyboard shortcuts")}</DropdownItem>
              {spec.menu?.map((m) => <DropdownItem key={m.label} onSelect={m.onSelect}>{tx(m.label)}</DropdownItem>)}
              <DropdownDivider />
              <DropdownItem onSelect={() => setNote(t("Moved to Trash · kept 30 days"))}>{t("Move to Trash")}</DropdownItem>
            </DropdownPopover>
          </Dropdown>
        </div>
      </div>

      {copy === "on" && <div className="flex flex-wrap items-center gap-2 border-b border-border-table bg-background-secondary-default px-3 py-2"><span className="min-w-0 flex-1 text-body-regular text-text-secondary">{t("You're on a copy of {name}. Sends are off here.", { name: spec.name })}</span><Pay label={t("Apply to {value1}", { value1: spec.name })} onClick={() => { setCopy("applied"); setNote(t("Applied to {value1}", { value1: spec.name })); }} /><Quiet onClick={() => { setCopy("off"); setNote(t("Copy discarded")); }}>{t("Discard")}</Quiet></div>}
      {spec.above}

      {/* View tabs */}
      <div className="flex min-w-0 items-center gap-1 overflow-x-auto px-2 pt-2 [scrollbar-width:none]">
        {/* Only the tabs sit in the tab list; More and Save sit beside it. */}
        <div role="tablist" aria-label={t("Views")} onKeyDown={tabKeys} className="flex min-w-0 items-center gap-1">{tabs.map((v, i) => <button key={v.id} type="button" role="tab" aria-selected={view === v.id} tabIndex={tabIndexFor(view === v.id, i === 0, tabs.some((item) => item.id === view))} onClick={() => setView(v.id)} className={tab(view === v.id)}>{v.label}<span className="text-text-tertiary tabular-nums">{count(v).toLocaleString("en-US")}</span></button>)}</div>
        {moreTabs.length > 0 && (
          <Dropdown>
            <DropdownTrigger className={tab(moreTabs.some((v) => v.id === view))}>{moreTabs.find((v) => v.id === view)?.label ?? t("More")}<RiArrowDownSLine className="size-4" aria-hidden /></DropdownTrigger>
            <DropdownPopover aria-label={t("More views")} placement="bottom start" className="w-56">{moreTabs.map((v) => <DropdownItem key={v.id} selected={view === v.id} onSelect={() => setView(v.id)}><span className="flex w-full justify-between gap-3"><span>{v.label}</span><span className="text-text-tertiary tabular-nums">{count(v)}</span></span></DropdownItem>)}</DropdownPopover>
          </Dropdown>
        )}
        <button type="button" aria-label={t("Save these filters as a view")} data-hint={t("Save these filters as a view")} onClick={() => setNote(t("View saved"))} className="flex size-9 shrink-0 cursor-pointer items-center justify-center rounded-full text-foreground-icon-tertiary hover:bg-background-secondary-hover max-lg:size-11"><RiAddLine className="size-4" aria-hidden /></button>
      </div>

      {/* Bulk bar */}
      {selected.length > 0 && (
        <div className="mx-2 mt-2 flex flex-wrap items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2 max-sm:fixed max-sm:inset-x-3 max-sm:bottom-3 max-sm:z-30 max-sm:mx-0 max-sm:bg-background-primary-default max-sm:shadow-dropdown">
          <span className="text-body-medium text-text-primary tabular-nums">{allOn && big ? t("All {value1} selected", { value1: total.toLocaleString("en-US") }) : t("{value1} selected", { value1: selected.length })}</span>
          <Quiet onClick={() => setSel(new Set())}>{t("Clear")}</Quiet>
          {(spec.bulk ?? []).map((b) => b.menu ? (
            <Dropdown key={b.label}>
              <DropdownTrigger className="flex min-h-9 cursor-pointer items-center gap-1 rounded-lg px-2 text-body-medium text-text-secondary hover:bg-background-secondary-hover">{tx(b.label)}<RiArrowDownSLine className="size-4" aria-hidden /></DropdownTrigger>
              <DropdownPopover aria-label={b.label} placement="bottom start" className="w-48">{b.menu.map((m) => <DropdownItem key={m} onSelect={() => { const col = cols.find((c) => c.label.toLowerCase() === b.label.replace(/^Change /, "").toLowerCase()); if (col) commit({ rows: rows.map((r) => (sel.has(r.id) ? { ...r, cells: { ...r.cells, [col.id]: m } } : r)) }, t("{value1} to {m} for {value3}", { value1: b.label.replace("Change", "Changed"), m: m, value3: selected.length })); }}>{m}</DropdownItem>)}</DropdownPopover>
            </Dropdown>
          ) : <Quiet key={b.label} onClick={() => { if (b.label === "Keep" || b.label === "Skip") keep(selected.map((r) => r.id), b.label); setNote(`${b.label} · ${selected.length}`); }}>{tx(b.label)}</Quiet>)}
          <Quiet onClick={() => archive([...sel])}><RiArchiveLine className="size-4" aria-hidden />{t("Archive")}</Quiet>
          {spec.bulkPrimary && <span className="ms-auto"><Pay label={spec.bulkPrimary(allOn && big ? total : selected.length).label} price={spec.bulkPrimary(allOn && big ? total : selected.length).price} onClick={() => setNote(t("Running"))} /></span>}
        </div>
      )}

      <div className="flex min-h-0 flex-1">
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          {/* Phone: row cards with Keep / Skip */}
          <div className="flex min-h-0 flex-1 flex-col divide-y divide-border-table overflow-y-auto sm:hidden">
            {shown.slice(0, 30).map((r) => { const item = spec.title(r); return (
              <div key={r.id} className="flex flex-col gap-2 px-3 py-3">
                <button type="button" onClick={() => spec.onRecord?.(r)} className="flex min-w-0 cursor-pointer flex-col text-start"><span className="truncate text-body-medium text-text-primary">{item.title}</span>{item.sub && <span className="truncate text-body-2-regular text-text-tertiary">{item.sub}</span>}</button>
                <div className="flex items-center gap-2">
                  {spec.phoneKeep !== true
                    ? <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{visible.filter((c) => { const x = cellText(r.cells[c.id]); return x && !`${item.title} ${item.sub ?? ""}`.includes(x); }).slice(0, 3).map((c) => `${c.label} ${cellText(r.cells[c.id])}`).join(" · ")}</span>
                    : <span className="min-w-0 flex-1 truncate text-body-2-regular text-text-secondary">{visible.map((c) => cellText(r.cells[c.id])).filter((x) => x && !`${item.title} ${item.sub ?? ""}`.includes(x)).slice(0, 2).join(" · ")}</span>}
                  {spec.phoneKeep !== true ? null : kept[r.id] ? <span className="text-body-2-regular text-text-tertiary">{kept[r.id] === "Keep" ? t("Kept") : t("Skipped")}</span> : <>
                    <button type="button" onClick={() => keep([r.id], "Skip")} className="h-11 cursor-pointer rounded-xl px-3 text-body-2-medium text-text-secondary ring-1 ring-inset ring-border-button-default">{t("Skip")}</button>
                    <button type="button" onClick={() => keep([r.id], "Keep")} className="h-11 cursor-pointer rounded-xl bg-background-secondary-hover px-3 text-body-2-medium text-text-primary">{t("Keep")}</button>
                  </>}
                </div>
              </div>
            ); })}
            <p className="px-3 py-3 text-body-2-regular text-text-tertiary">{t("Open on a computer to add or edit columns.")}</p>
          </div>

          {/* Desktop grid */}
          <div ref={gridRef} className="hidden min-h-0 flex-1 overflow-auto sm:block">
            {shown.length === 0 ? <p className="px-4 py-10 text-center text-body-regular text-text-secondary">{rows.some((r) => !r.archived) ? t("No {nN} match this view.", { nN: nN }) : t("No {nN} yet.", { nN: nN })}</p> : (
              <ContextMenuTrigger>
              <table data-narrow={narrow ? "" : undefined} className="[&[data-narrow]_[data-col-icon]]:hidden [&[data-narrow]]:table-fixed w-max min-w-full border-separate border-spacing-0 text-body-regular text-text-primary">
                <thead className="sticky top-0 z-20">
                  <tr>
                    {!narrow && <th className="sticky left-0 z-30 w-10 border-b border-border-table bg-background-primary-default px-2 text-start"><Checkbox slot={null} aria-label={t("Select all rows")} isSelected={allOn} isIndeterminate={selected.length > 0 && !allOn} onChange={(v) => setSel(v ? new Set(shown.map((r) => r.id)) : new Set())} /></th>}
                    {!narrow && <th className="sticky left-10 z-30 w-12 border-b border-border-table bg-background-primary-default px-1 text-end text-body-2-regular font-normal text-text-tertiary">#</th>}
                    {visible.map((c, ci) => (
                      <th key={c.id} style={{ width: colW(c, ci), minWidth: colW(c, ci), ...(ci < frozen ? { left: lead + visible.slice(0, ci).reduce((n, x, i) => n + colW(x, i), 0) } : {}) }} className={cx("group/h relative border-b border-s border-border-table bg-background-primary-default px-1.5 py-1 text-start font-normal", ci < frozen && "sticky z-30")}>
                        <Head c={c} rows={rows} total={loadedRows} onRun={() => runCol(c)} onPanel={setPanel}
                          onRename={(label) => commit({ cols: cols.map((x) => (x.id === c.id ? { ...x, label } : x)) }, t("Renamed to {label}", { label: label }))}
                          onDuplicate={() => commit({ cols: [...cols.slice(0, cols.indexOf(c) + 1), { ...c, id: `${c.id}-copy`, label: `${c.label} (copy)` }, ...cols.slice(cols.indexOf(c) + 1)], rows: rows.map((r) => ({ ...r, cells: { ...r.cells, [`${c.id}-copy`]: r.cells[c.id] } })) }, t("Duplicated"))}
                          onInsert={() => setPanel("catalog")}
                          onHide={() => setHidden(new Set([...hidden, c.id]))}
                          onClear={() => commit({ rows: rows.map((r) => ({ ...r, cells: { ...r.cells, [c.id]: { state: "notrun" as const } } })) }, t("Cleared {value1}", { value1: c.label }))}
                          onDelete={() => { const deps = dependents(c, cols); if (deps.length) setBlocked({ col: c, deps }); else commit({ cols: cols.filter((x) => x.id !== c.id) }, t("Deleted {value1}", { value1: c.label })); }}
                          onSort={(dir) => setSorts([{ col: c.id, dir }])} onFilter={() => { setFilters([...filters, { col: c.id, op: "is not empty", value: "", join: "and" }]); setPanel("filter"); }} />
                        {/* Drag the edge to resize (double-click: back to the default width). */}
                        <span role="separator" aria-orientation="vertical" aria-label={t("Resize {value1}", { value1: c.label })} data-hint={t("Drag to resize")}
                          onDoubleClick={() => setCols((cs) => cs.map((x) => (x.id === c.id ? { ...x, width: 180 } : x)))}
                          onPointerDown={(e) => { e.preventDefault(); const x0 = e.clientX, w0 = c.width ?? 180; const move = (ev: PointerEvent) => setCols((cs) => cs.map((x) => (x.id === c.id ? { ...x, width: Math.max(80, Math.min(640, w0 + ev.clientX - x0)) } : x))); const up = () => { window.removeEventListener("pointermove", move); window.removeEventListener("pointerup", up); }; window.addEventListener("pointermove", move); window.addEventListener("pointerup", up); }}
                          className="absolute inset-y-0 -end-1 z-10 w-2 cursor-col-resize after:absolute after:inset-y-1 after:start-1/2 after:w-px after:bg-transparent hover:after:bg-border-focus-ring" />
                      </th>
                    ))}
                    <th className="border-b border-s border-border-table bg-background-primary-default px-2"><button type="button" aria-label={t("Add column")} data-hint={t("Add column")} onClick={() => setPanel("catalog")} className="flex size-8 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-secondary-hover"><RiAddLine className="size-4" aria-hidden /></button></th>
                  </tr>
                </thead>
                <tbody>
                  {virt && virt.top > 0 && <tr aria-hidden style={{ height: virt.top }}><td colSpan={visible.length + (narrow ? 1 : 3)} /></tr>}
                  {(virt ? virt.items.map((i) => paged[i]!) : paged).map((r, vi) => { const pi = virt ? virt.items[vi]! : vi;
                    const ri = (page - 1) * PAGE + pi;
                    const on = sel.has(r.id);
                    return (
                      <tr key={r.id} onContextMenu={() => setCtxRow(r)} draggable onDragStart={() => setDrag(r.id)} onDragOver={(e) => e.preventDefault()} onDrop={() => { if (!drag || drag === r.id) return; const from = rows.findIndex((x) => x.id === drag), to = rows.findIndex((x) => x.id === r.id); const n = [...rows]; const [m] = n.splice(from, 1); n.splice(to, 0, m!); commit({ rows: n }, t("Moved the row")); setDrag(null); }}
                        className={cx("group/row", on ? "bg-background-secondary-default" : "hover:bg-background-secondary-hover/40")}>
                        {!narrow && <td className={cx("sticky left-0 z-10 border-b border-border-table px-2", on ? "bg-background-secondary-default" : "bg-background-primary-default")}><Checkbox slot={null} aria-label={t("Select row {value1}", { value1: ri + 1 })} isSelected={on} onChange={(v) => { const n = new Set(sel); if (v) n.add(r.id); else n.delete(r.id); setSel(n); }} /></td>}
                        {!narrow && <td className="sticky left-10 z-10 border-b border-border-table bg-background-primary-default px-1 text-end">
                          <span className="flex items-center justify-end gap-0.5">
                            <RiDraggable className="size-3.5 cursor-grab text-foreground-icon-tertiary opacity-0 group-hover/row:opacity-100" aria-hidden />
                            <button type="button" aria-label={t("Run row {value1}", { value1: ri + 1 })} data-hint={t("Run this row")} onClick={() => runRow(r)} className="hidden size-6 cursor-pointer items-center justify-center rounded-md text-foreground-icon-secondary hover:bg-background-secondary-hover group-hover/row:flex"><RiPlayFill className="size-3.5" aria-hidden /></button>
                            <button type="button" data-hint={t("Open the record")} onClick={() => spec.onRecord?.(r)} className="min-w-5 cursor-pointer text-body-2-regular text-text-tertiary tabular-nums hover:underline group-hover/row:hidden">{ri + 1}</button>
                          </span>
                        </td>}
                        {visible.map((c, ci) => (
                          <td key={c.id} style={ci < frozen ? { left: lead + visible.slice(0, ci).reduce((n, x, i) => n + colW(x, i), 0) } : undefined}
                            className={cx(narrow ? "h-9" : "h-10", "max-w-0 border-b border-s border-border-table p-0", ci < frozen && "sticky z-10 bg-background-primary-default", c.num && "text-end", pk === "cell" && pa === r.id && pb === c.id && "ring-2 ring-inset ring-border-focus-ring")}>
                            <button type="button" onClick={() => (ci === 0 && spec.onRecord ? spec.onRecord(r) : setPanel(`cell:${r.id}:${c.id}`))} className={cx("flex w-full min-w-0 cursor-pointer", narrow ? "h-9" : "h-10", "items-center gap-1.5 px-2.5 text-start", c.num && "justify-end")}>
                              <CellView c={r.cells[c.id]} col={c} />
                            </button>
                          </td>
                        ))}
                        <td className="border-b border-s border-border-table" />
                      </tr>
                    );
                  })}
                  {virt && virt.bottom > 0 && <tr aria-hidden style={{ height: virt.bottom }}><td colSpan={visible.length + (narrow ? 1 : 3)} /></tr>}
                  {spec.blankRows !== false && <tr><td colSpan={visible.length + (narrow ? 1 : 3)} className="border-b border-border-table px-2 py-1.5">
                    <span className="flex items-center gap-1"><Quiet onClick={() => addRows(1)}><RiAddLine className="size-4" aria-hidden />{t("New {noun}", { noun: tx(n1) })}</Quiet><Quiet onClick={() => addRows(10)}>{t("Add 10")} {tx(nN)}</Quiet></span>
                  </td></tr>}
                </tbody>
              </table>
              {/* Right-click a row (BoardUI's Context menu). */}
              <ContextMenu aria-label={t("Row actions")} onAction={(k) => { if (!ctxRow) return; if (k === "open") spec.onRecord ? spec.onRecord(ctxRow) : setPanel(`cell:${ctxRow.id}:${visible[0]?.id}`); else if (k === "run") runRow(ctxRow); else if (k === "select") setSel(new Set([...sel, ctxRow.id])); else if (k === "archive") archive([ctxRow.id]); }}>
                <ContextMenuItem id="open">{t("Open")}</ContextMenuItem>
                <ContextMenuItem id="run">{t("Run this row")}</ContextMenuItem>
                <ContextMenuItem id="select">{t("Select")}</ContextMenuItem>
                <ContextMenuSeparator />
                <ContextMenuItem id="archive" variant="danger">{t("Archive")}</ContextMenuItem>
              </ContextMenu>
              </ContextMenuTrigger>
            )}
          </div>

          {blocked && <DependentsDialog col={blocked.col} deps={blocked.deps} onCancel={() => setBlocked(null)} onDelete={() => { const gone = new Set([blocked.col.id, ...blocked.deps.map((d) => d.id)]); commit({ cols: cols.filter((x) => !gone.has(x.id)) }, tn(blocked.deps.length, "Deleted {column} and {count} column that used it", "Deleted {column} and {count} columns that used it", { column: blocked.col.label })); setBlocked(null); }} />}
          {/* Footer: true count, running line with Stop, big import, linked tables */}
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-border-table px-3 py-2 text-body-2-regular text-text-tertiary">
            {spec.linked && <span className="flex items-center gap-1">{spec.linked.map((l) => <button key={l.id} type="button" onClick={l.onOpen} className={tab(!!l.active)}>{l.label}{l.count !== undefined && <span className="text-text-tertiary tabular-nums">{l.count.toLocaleString("en-US")}</span>}</button>)}</span>}
            <span className="tabular-nums">{big ? t("{shown} shown · {total} in the table, scroll to load more", { shown: shown.length.toLocaleString("en-US"), total: total.toLocaleString("en-US") }) : t("{count} shown", { count: shown.length.toLocaleString("en-US") })}</span>
            {spec.importing && <span className="flex items-center gap-2 text-text-secondary"><span className="block h-1 w-28 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-neutral-400" style={{ width: `${Math.round((spec.importing[0] / spec.importing[1]) * 100)}%` }} /></span><span className="tabular-nums">{t("Importing {done} of {total} · keeps going if you leave", { done: spec.importing[0].toLocaleString("en-US"), total: spec.importing[1].toLocaleString("en-US") })}</span></span>}
            {pages > 1 && <Pagination page={Math.min(page, pages)} totalPages={pages} onChange={setPage} className="ms-auto" />}
            {running && <span className="ms-auto flex items-center gap-2 text-text-secondary">{tx(running)}<Quiet onClick={() => { setRunning(undefined); setNote(t("Stopped. You're only charged for what was found.")); }}>{t("Stop")}</Quiet></span>}
            <button type="button" aria-label={t("Keyboard shortcuts")} data-hint={t("Keyboard shortcuts (?)")} onClick={() => setPanel("keys")} className={cx("flex size-8 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-secondary-hover", !running && "ms-auto")}><RiKeyboardLine className="size-4" aria-hidden /></button>
          </div>
        </div>

        {/* One side panel at a time; in a narrow table (a panel beside the chat) it covers the table instead of squeezing it. */}
        {panel && (
          <div className={cx("max-lg:fixed max-lg:inset-x-0 max-lg:bottom-0 max-lg:top-16 max-lg:z-40 max-lg:rounded-t-3xl max-lg:shadow-dropdown max-lg:overflow-hidden lg:flex", width > 0 && width < 900 && "lg:absolute lg:inset-0 lg:z-30 lg:bg-background-primary-default [&>aside]:lg:w-full [&>aside]:lg:border-s-0")}>
            {pk === "catalog" && <CatalogPanel onClose={() => setPanel(null)} onPick={(id) => setPanel(`setup:${id}`)} />}
            {pk === "setup" && <SetupPanel id={pa!} cols={cols} onClose={() => setPanel(null)} onBack={() => setPanel("catalog")} onAdd={addCol} />}
            {pk === "cell" && panelRow && panelCol && <CellPanel key={panel} row={panelRow} col={panelCol} cell={panelRow.cells[panelCol.id]} onClose={() => setPanel(null)} onPatch={(p) => patchCell(panelRow.id, panelCol.id, p)} onAddColumn={(l) => commit({ cols: [...cols, { id: `f-${l}`, label: l, kind: "data", from: panelCol.label }] }, t("Added {l} as a column", { l: l }))} onRun={() => runRow(panelRow)} />}
            {pk === "coverage" && panelCol && <CoveragePanel col={panelCol} onClose={() => setPanel(null)} onFilter={(item) => { setFilters([{ col: panelCol.id, op: "contains", value: "", join: "and" }]); setNote(t("Showing rows found by {item}", { item: item })); setQ(""); setPanel(null); }} />}
            {pk === "filter" && <FilterPanel cols={cols} filters={filters} setFilters={setFilters} onClose={() => setPanel(null)} />}
            {pk === "sort" && <SortPanel cols={cols} sorts={sorts} setSorts={setSorts} onClose={() => setPanel(null)} />}
            {pk === "columns" && <ColumnsPanel cols={cols} hidden={hidden} frozen={frozen} setFrozen={setFrozen} toggle={(id) => setHidden((h) => { const n = new Set(h); if (n.has(id)) n.delete(id); else n.add(id); return n; })} move={(id, d) => { const i = cols.findIndex((c) => c.id === id); const j = i + d; if (j < 0 || j >= cols.length) return; const n = [...cols]; [n[i], n[j]] = [n[j]!, n[i]!]; commit({ cols: n }); }} onClose={() => setPanel(null)} />}
            {pk === "runs" && <RunsPanel onClose={() => setPanel(null)} />}
            {pk === "settings" && <SettingsPanel name={spec.name} onClose={() => setPanel(null)} />}
            {pk === "addmany" && spec.addMany && (() => { const am = spec.addMany; return (
              <Side title={t("Add {value1}", { value1: am.noun[1] })} sub={t("Paste one per line, upload a CSV, or pick suggestions")} onClose={() => setPanel(null)}>
                <AddMany noun={am.noun} existing={rows.filter((r) => !r.archived).map((r) => cellText(r.cells[am.column]))} suggestions={am.suggestions} options={am.options} price={am.price}
                  onCancel={() => setPanel(null)}
                  onAdd={(items) => { void am.onAdd?.(items); commit({ rows: [...items.map((v, i) => ({ id: `n${Date.now()}${i}`, cells: { [am.column]: v } })), ...rows] }, tn(items.length, "Added {count} {noun}", "Added {count} {noun}", { noun: tx(items.length === 1 ? am.noun[0] : am.noun[1]) })); setPanel(null); }} />
              </Side>
            ); })()}
            {pk === "dedupe" && <DedupePanel rows={rows.filter((r) => !r.archived)} keyCol={cols.find((c) => c.kind === "email" || c.id === "domain")?.id ?? cols[0]!.id} label={(r) => { const item = spec.title(r); return `${item.title}${item.sub ? ` · ${item.sub}` : ""}`; }} onClose={() => setPanel(null)} onApply={(ids) => { commit({ rows: rows.filter((r) => !ids.includes(r.id)) }, tn(ids.length, "Removed {count} duplicate", "Removed {count} duplicates")); setPanel(null); }} />}
            {pk === "copy" && <CopyPanel onClose={() => setPanel(null)} onStart={() => { setCopy("on"); setPanel(null); }} />}
            {pk === "rowsin" && <RowsInPanel sources={spec.sources ?? []} onClose={() => setPanel(null)} />}
            {pk === "keys" && <KeysPanel onClose={() => setPanel(null)} />}
          </div>
        )}
      </div>
    </div>
  );
}

function CellView({ c, col }: { c: CellIn; col: TCol }) {
  const x = asCell(c);
  const text = x.v ?? (x.state ? tx(STATE_WORDS[x.state]) : "");
  const quiet = !x.v;
  return (
    <>
      {x.v && col.logo && <Logo name={x.v} size={18} />}
      {x.v && col.kind === "email" && x.state !== "risky" && <RiCheckboxCircleFill className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />}
      {x.state === "risky" && <span className="shrink-0 text-body-2-regular text-text-tertiary">{t("Risky")}</span>}
      <span className={cx("min-w-0 truncate", quiet ? "text-text-tertiary" : "text-text-primary", col.num && "tabular-nums")} data-hint={x.error ?? (x.state && !x.v ? hintFor(text) : undefined)} data-hint-cut="">{text}{x.error && ` · ${x.error.split(":")[0]}`}</span>
      {x.locked && <RiLockLine className="size-3.5 shrink-0 text-foreground-icon-tertiary" aria-label={t("Locked")} />}
      {x.history && x.history.length > 0 && <span className="ms-auto size-1.5 shrink-0 rounded-full bg-neutral-400" data-hint={t("Changed · see earlier values")} />}
      {x.comments && x.comments.length > 0 && <span className="shrink-0 text-body-2-regular text-text-tertiary tabular-nums" data-hint={t("Comments")}>{x.comments.length}</span>}
    </>
  );
}

function Head({ c, rows, total, onRun, onPanel, onRename, onDuplicate, onInsert, onHide, onClear, onDelete, onSort, onFilter }: {
  c: TCol; rows: TRow[]; total: number; onRun: () => void; onPanel: (p: string) => void; onRename: (l: string) => void; onDuplicate: () => void; onInsert: () => void; onHide: () => void; onClear: () => void; onDelete: () => void; onSort: (d: "asc" | "desc") => void; onFilter: () => void;
}) {
  const I = ICON[c.kind] ?? RiText;
  const fill = rows.filter((r) => !!asCell(r.cells[c.id]).v).length; // not-a-count: the column's fill bar
  const pct = total ? Math.round((fill / total) * 100) : 0;
  const runs = !["text", "number", "date", "url", "checkbox", "pick", "person", "file"].includes(c.kind);
  return (
    <div className="flex items-center gap-0.5">
      <Dropdown>
        <DropdownTrigger aria-label={t("{value1} column menu", { value1: c.label })} className="flex min-w-0 flex-1 cursor-pointer flex-col gap-1 rounded-lg px-1 py-1 text-start outline-none hover:bg-background-secondary-hover focus-visible:ring-2 focus-visible:ring-border-focus-ring">
          <span className="flex w-full items-center gap-1.5"><I data-col-icon className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden /><span className="min-w-0 flex-1 truncate text-body-2-medium text-text-secondary">{tx(c.label)}</span></span>
          {runs && <span className="flex items-center gap-1.5" data-hint={t("{fill} of {total} filled{value3}", { fill: fill, total: total, value3: c.from ? ` · ${c.from}` : "" })}><span className="block h-1 flex-1 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-neutral-400" style={{ width: `${pct}%` }} /></span><span className="text-body-2-regular text-text-tertiary tabular-nums">{pct}%</span></span>}
        </DropdownTrigger>
        <DropdownPopover aria-label={tx(c.label)} placement="bottom start" className="w-64">
          {runs && <DropdownItem onSelect={() => onPanel(`setup:${catalogItem(c.id.replace(/-\d+$/, ""))?.id ?? "work-email"}`)}>{t("Edit")}{c.from ? ` · ${c.from}` : ""}</DropdownItem>}
          {runs && <DropdownItem onSelect={onRun}><MenuPrice label={t("Run on empty rows")} price={c.price} /></DropdownItem>}
          {c.tools && <DropdownItem onSelect={() => onPanel(`setup:work-email`)}>{t("Edit tools")}</DropdownItem>}
          {c.tools && <DropdownItem onSelect={() => onPanel(`coverage:${c.id}`)}>{t("Coverage")}</DropdownItem>}
          {runs && <DropdownItem onSelect={() => onPanel(`setup:${catalogItem(c.id.replace(/-\d+$/, ""))?.id ?? "work-email"}`)}>{t("When it runs")}</DropdownItem>}
          <DropdownDivider />
          <DropdownItem onSelect={() => onSort("asc")}>{t("Sort A → Z")}</DropdownItem>
          <DropdownItem onSelect={() => onSort("desc")}>{t("Sort Z → A")}</DropdownItem>
          <DropdownItem onSelect={onFilter}>{t("Filter by this column")}</DropdownItem>
          <DropdownDivider />
          <DropdownItem onSelect={() => { const l = typeof window !== "undefined" ? window.prompt(t("Rename the column"), c.label) : null; if (l) onRename(l); }}>{t("Rename")}</DropdownItem>
          <DropdownItem onSelect={onInsert}>{t("Insert a column")}</DropdownItem>
          <DropdownItem onSelect={onDuplicate}>{t("Duplicate")}</DropdownItem>
          <DropdownItem onSelect={onHide}>{t("Hide")}</DropdownItem>
          {c.kind === "ai" && <DropdownItem>{t("Save as a saved AI column")}</DropdownItem>}
          <DropdownItem onSelect={onClear}>{t("Clear values")}</DropdownItem>
          <DropdownItem onSelect={onDelete}>{t("Delete column")}</DropdownItem>
        </DropdownPopover>
      </Dropdown>
      {runs && <button type="button" aria-label={t("Run {value1}", { value1: c.label })} data-hint={t("Run {value1} on empty rows{value2}", { value1: c.label, value2: c.price ? t(" · {price} a row", { price: c.price }) : "" })} onClick={onRun} className="flex size-7 shrink-0 cursor-pointer items-center justify-center rounded-md text-foreground-icon-secondary opacity-0 group-hover/h:opacity-100 hover:bg-background-secondary-hover focus-visible:opacity-100"><RiPlayFill className="size-3.5" aria-hidden /></button>}
    </div>
  );
}

function MenuPrice({ label, price }: { label: string; price?: string }) {
  return <span className="flex w-full justify-between gap-3"><span>{label}</span>{price && !/^free/i.test(price) && <span className="text-[12px] text-text-tertiary tabular-nums">{price}</span>}</span>;
}

function ToolBtn({ icon: I, label, onClick, on }: { icon: Icon; label: string; onClick?: () => void; on?: boolean }) {
  return <button type="button" onClick={onClick} aria-pressed={on} className={cx("flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-2.5 text-body-medium whitespace-nowrap max-lg:h-11", on ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}><I className="size-4 text-foreground-icon-secondary" aria-hidden /><span className="@max-4xl:sr-only">{label}</span></button>;
}
function IconBtn({ icon: I, label, onClick, disabled }: { icon: Icon; label: string; onClick?: () => void; disabled?: boolean }) {
  return <button type="button" aria-label={label} data-hint={label} onClick={onClick} disabled={disabled} className="flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-secondary-hover disabled:cursor-default disabled:opacity-30 max-lg:size-11"><I className="size-4" aria-hidden /></button>;
}


/** Columns that use this one: as an input, in their "Only run if", or (a waterfall's email) as what they check. */
function dependents(c: TCol, cols: TCol[]): TCol[] {
  return cols.filter((x) => x.id !== c.id && (x.inputs?.includes(c.id) || x.inputs?.includes(c.label) || (x.onlyIf ?? "").toLowerCase().startsWith(c.label.toLowerCase())));
}

function DependentsDialog({ col, deps, onCancel, onDelete }: { col: TCol; deps: TCol[]; onCancel: () => void; onDelete: () => void }) {
  // Focus starts on Cancel (the safe choice); Escape or a press outside cancels.
  return (
    <Dialog role="alertdialog" label={t("Delete {value1}?", { value1: col.label })} onClose={onCancel} overlayClassName="fixed inset-0 z-[110] flex items-center justify-center bg-black/40 p-4" className="relative flex w-full max-w-[420px] flex-col gap-4 rounded-3xl bg-background-primary-default p-6 shadow-dropdown">
        <div className="flex flex-col gap-1">
          <h2 className="text-[16px] leading-6 font-semibold text-text-primary">{t("Delete")} {tx(col.label)}?</h2>
          <p className="text-[14px] leading-5 text-text-secondary">{deps.length === 1 ? t("This column uses it, so it would stop working:") : t("These {value1} columns use it, so they would stop working:", { value1: deps.length })}</p>
        </div>
        <ul className="flex flex-col rounded-2xl bg-background-secondary-default px-3">
          {deps.map((d) => <li key={d.id} className="flex min-h-11 items-center border-b border-separator-border py-2 text-[14px] leading-5 text-text-primary last:border-b-0">{tx(d.label)}<span className="ms-auto text-[13px] text-text-tertiary">{d.inputs?.some((i) => i === col.id || i === col.label) ? t("Uses it as an input") : t("Only runs if it's set")}</span></li>)}
        </ul>
        <div className="flex justify-end gap-2">
          <Quiet onClick={onCancel} autoFocus>{t("Cancel")}</Quiet>
          <Pay label={deps.length === 1 ? t("Delete both") : t("Delete all {value1}", { value1: deps.length + 1 })} variant="danger" onClick={onDelete} />
        </div>
    </Dialog>
  );
}
