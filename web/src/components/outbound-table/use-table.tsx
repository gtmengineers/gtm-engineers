"use client";
import { everyVisible, adaptivePoll } from "@/lib/poll";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { downloadCsv, downloadXlsx } from "@/lib/csv";
import { post, type Action } from "@/components/outbound-agent";
import { useFix, useListScore } from "@/components/outbound-listscore";
import { EMPTY_VIEW, passes, sorter, type ViewSpec } from "@/components/outbound-tabletools";
import type { Column, View, PipelineTableProps } from "./types";
import { WIDTH, KIND_WIDTH, plural } from "./shared";
import { toast } from "./toasts";
import { sidePanels } from "./side-panels";
import { fetchAllRows, PartialExport, reloadDepth } from "./paging";

/** Everything the table holds and does: its state, loading and polling, runs, undo, the view, the visible window of rows
 *  and the keyboard. The pieces of the table read it as one object (TableState). */
export function usePipelineTable({ tableId, threadId, openReview = false, embed, ask, back, find: findHooks, guide, shell }: PipelineTableProps) {
  const [view, setView] = useState<View | null>(null);
  const [prefill, setPrefill] = useState<{ text: string; n: number } | null>(null);
  const [find, setFind] = useState("");
  const [filter, setFilter] = useState("all");
  const [checked, setChecked] = useState<Set<string>>(new Set());
  const [menu, setMenu] = useState<string | null>(null);
  const [sel, setSel] = useState<{ row: string; col: Column } | null>(null);
  // The Assistant starts closed: it opens on its button, on an empty table, or when something asks it.
  const [panel, setPanel] = useState(false);
  const [review, setReview] = useState<string[] | "all" | null>(openReview ? "all" : null);
  // From Review's "Ready in your lists": ?review=1 opens Review and send.
  useEffect(() => { if (typeof window === "undefined") return; const u = new URL(window.location.href); if (u.searchParams.get("review") === "1") { setReview("all"); u.searchParams.delete("review"); window.history.replaceState(null, "", u.toString()); } }, []);
  const [err, setErr] = useState<string | null>(null);
  const [enrich, setEnrich] = useState<string[] | null>(null);  // rows picked for Enrich; the panel shows while set
  // Columns by hand: add, a column's providers, coverage, run settings; a coverage slice filters the rows.
  const [colPanel, setColPanel] = useState<null | { mode: "add"; item?: string; text?: string } | { mode: "sources" } | { mode: "providers" | "coverage" | "settings" | "edit"; key: string }>(null);
  const [idFilter, setIdFilter] = useState<{ label: string; ids: string[] } | null>(null);
  // Filter, sort, hidden columns and saved views.
  const [vs, setVs] = useState<ViewSpec>(() => ({ ...EMPTY_VIEW, hidden: shell?.hidden ?? [], ...(shell?.presets?.find((p) => p.id === shell?.initialPreset)?.spec ?? {}) }));
  const [dedupe, setDedupe] = useState(false);
  // Proposed segments: opens on its own when a plan sends you here with ?segments=1.
  const [segs, setSegs] = useState(false); const [viewsKey, setViewsKey] = useState(0);
  useEffect(() => { if (!embed && typeof window !== "undefined" && new URLSearchParams(location.search).get("segments") === "1") setSegs(true); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  // From More tools: /outbound/t/<id>?next=1 opens the suggested next steps for every row, once rows are in.
  const nextOpened = useRef(false);
  useEffect(() => {
    if (embed || nextOpened.current || !view?.rows?.length || typeof window === "undefined" || new URLSearchParams(location.search).get("next") !== "1") return;
    nextOpened.current = true; setSel(null); setColPanel(null); setEnrich(view.rows.map((r: any) => r.id)); openPanel(true);
  }, [view?.rows?.length]); // eslint-disable-line react-hooks/exhaustive-deps
  // Find › Start from a source: /outbound/t/<id>?source=<kind> opens Rows in with that source.
  // An empty table (a new one from Tables › + New table) opens Add rows by itself, unless it came with an ask.
  const emptyOpened = useRef(false);
  useEffect(() => { if (embed || guide || emptyOpened.current || !view || view.total_rows > 0 || view.runs.length || typeof window === "undefined") return; emptyOpened.current = true; const qs = new URLSearchParams(location.search); if (qs.get("assistant")) { setPanel(true); return; } if (!qs.get("source") && !qs.get("ask")) { setColPanel({ mode: "sources" }); setPanel(true); } }, [view]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (embed || typeof window === "undefined") return; const k = new URLSearchParams(location.search).get("source"); if (k) { setColPanel({ mode: "sources", preset: k } as any); setPanel(true); } }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const [modal, setModal] = useState<null | "share" | "template" | "runs" | "settings">(null);
  const [schedOpen, setSchedOpen] = useState(0);
  const [fullOf, setFullOf] = useState<string | null>(null);   // sandbox: the real table, read-only
  // Row height: short, medium or tall (tall shows three lines); kept per table in this browser.
  const [rowH, setRowH] = useState<"short" | "medium" | "tall">("medium");
  useEffect(() => { try { const v = localStorage.getItem(`tb-rowh-${tableId}`); if (v === "short" || v === "tall") setRowH(v); } catch {} }, [tableId]);
  const pickRowH = (v: "short" | "medium" | "tall") => { setRowH(v); try { localStorage.setItem(`tb-rowh-${tableId}`, v); } catch {} };
  const [preset, setPreset] = useState<string | null>(shell?.initialPreset ?? null);
  const [naming, setNaming] = useState<string | null>(null);
  const [talkCounts, setTalkCounts] = useState<Record<string, number>>({});
  const loadCounts = useCallback(() => { fetch(`/api/outbound/tableops?table_id=${tableId}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setTalkCounts(j.comment_counts ?? {})).catch(() => {}); }, [tableId]);
  useEffect(() => { loadCounts(); }, [loadCounts]);
  const [say, setSay] = useState<{ text: string; n: number } | null>(null);
  // Table chrome: run dialog per column, + Add column menu, search toggle, saving pill.
  const [runDlg, setRunDlg] = useState<Column | null>(null);
  const [saving, setSaving] = useState(0);
  const [edited, setEdited] = useState(false);
  const editTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [autoScroll, setAutoScroll] = useState(false);
  const [live, setLive] = useState(true);
  const [statusDetail, setStatusDetail] = useState(true);
  useEffect(() => { try { setAutoScroll(localStorage.getItem("tb-autoscroll") === "1"); setLive(localStorage.getItem("tb-live") !== "0"); setStatusDetail(localStorage.getItem("tb-status-detail") !== "0"); } catch {} }, []);
  const keepPref = (k: string, v: boolean) => { try { localStorage.setItem(k, v ? "1" : "0"); } catch {} };
  const [tabs, setTabs] = useState<{ workbook: string | null; tables: { id: string; name: string; rows: number; last_run: string | null }[] }>({ workbook: null, tables: [] });
  const [overview, setOverview] = useState(false); const [depGraph, setDepGraph] = useState(false); const [dragTab, setDragTab] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);   // a short confirmation in the status bar
  useEffect(() => { if (!note) return; const t = setTimeout(() => setNote(null), 5000); return () => clearTimeout(t); }, [note]);
  const [searchOpen, setSearchOpen] = useState(false);
  const [pop, setPop] = useState<{ row: string; col: Column; rect: DOMRect } | null>(null);
  const popAt = useRef(0);
  const [mapped, setMapped] = useState<string[]>([]);
  const [colDlg, setColDlg] = useState<null | { mode: "new"; at: number | null; type: string } | { mode: "rename"; col: Column }>(null);
  const [moreRows, setMoreRows] = useState(10);
  const [openFilter, setOpenFilter] = useState(0);
  const [wfOpen, setWfOpen] = useState(false);
  // Undo / redo: typed cells, renames, deleted rows (their typed values), and the view (filters, sort,
  // hidden columns). ⌘Z / ⌘⇧Z or the arrows by the Saved pill.
  type Step = { label: string; undo: () => Promise<void> | void; redo: () => Promise<void> | void };
  const [undos, setUndos] = useState<Step[]>([]); const [redos, setRedos] = useState<Step[]>([]);
  const record = (st: Step) => { setUndos((u) => [...u.slice(-49), st]); setRedos([]); setEdited(true); clearTimeout(editTimer.current); editTimer.current = setTimeout(() => setEdited(false), 1800); };
  async function undo() { const st = undos[undos.length - 1]; if (!st) return; setUndos((u) => u.slice(0, -1)); await busy(async () => st.undo()); setRedos((r) => [...r, st]); setNote(`Undid: ${st.label}`); loadTable(); }
  async function redo() { const st = redos[redos.length - 1]; if (!st) return; setRedos((r) => r.slice(0, -1)); await busy(async () => st.redo()); setUndos((u) => [...u, st]); setNote(`Redid: ${st.label}`); loadTable(); }
  // The view's changes are undoable as one step each (a short pause groups typing in a filter).
  const lastVs = useRef<string | null>(null); const vsTimer = useRef<any>(null);
  // Keyboard: arrows move between cells, Enter opens one, ⌘C copies it, ⌘F searches.
  const [focusAt, setFocusAt] = useState<{ r: number; c: number } | null>(null);
  const [saveDlg, setSaveDlg] = useState<null | { mode: "ai" | "step"; col: Column }>(null);
  // Sandbox: try changes on a copy with a few rows, then apply or discard.
  const [sbox, setSbox] = useState<null | "make" | "apply">(null);
  const router = useRouter();
  // Linked tables as tabs along the bottom: the company list and the people table its Find people made.
  const [names, setNames] = useState<Record<string, string>>({});
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setNames(Object.fromEntries((j.own ?? []).map((t: any) => [t.id, t.name])))).catch(() => {}); }, [tableId]);
  async function addBlankRows(n: number) { if (shell?.addRows) { router.push(shell.addRows.href); return; } const { ok, j } = await busy(() => post("/api/outbound/tableops", { action: "add_rows", table_id: tableId, n })); if (!ok) setErr(j.error); await loadTable(); requestAnimationFrame(() => { const g = document.querySelector(".pl-gridwrap"); if (g) g.scrollTop = g.scrollHeight; }); }   // columns the open Add column panel reads: their headers light up
  const busy = async <T,>(f: () => Promise<T>) => { setSaving((n) => n + 1); try { return await f(); } finally { setSaving((n) => n - 1); } };
  const [talk, setTalk] = useState<{ spoke: boolean; pending: string | null }>({ spoke: false, pending: null });
  const lastRun = useRef<string | null>(null);

  // Big tables: over 2,000 rows, filter, sort and search run on the server and rows come in pages.
  const big = useRef(false);
  const loaded = useRef(200);
  const qref = useRef<{ filters: any[]; sort: any; sorts?: any[]; q: string; ids?: string[]; archived?: boolean }>({ filters: [], sort: null, q: "" });
  const pageUrl = (offset: number, limit: number) => { const x = qref.current; return `/api/outbound/tables/${tableId}?offset=${offset}&limit=${limit}&filters=${encodeURIComponent(JSON.stringify(x.filters))}&sort=${encodeURIComponent(JSON.stringify(x.sort))}&q=${encodeURIComponent(x.q)}${x.sorts?.length ? `&sorts=${encodeURIComponent(JSON.stringify(x.sorts))}` : ""}${x.archived ? "&archived=1" : ""}${x.ids ? `&ids=${encodeURIComponent(JSON.stringify(x.ids))}` : ""}`; };
  const loadTable = useCallback(async () => {
    // A refresh reads back every row already loaded (in pages), so scrolling past 500 rows never loses them.
    if (big.current) { const v = await reloadDepth<View>(async (o, l) => { const r = await fetch(pageUrl(o, l), { cache: "no-store" }); return r.ok ? r.json() : null; }, Math.max(200, loaded.current)); if (v) setView(v); return; }
    const r = await fetch(`/api/outbound/tables/${tableId}`, { cache: "no-store" });
    if (!r.ok) return;
    const j = await r.json();
    if (j.total_rows > 2000) { big.current = true; return loadTable(); }
    setView(j);
  }, [tableId]); // eslint-disable-line react-hooks/exhaustive-deps
  const loadingMore = useRef(false);
  async function loadMore() {
    if (!big.current || loadingMore.current || !view || view.rows.length >= ((view as any).matching ?? 0)) return;
    loadingMore.current = true;
    const r = await fetch(pageUrl(view.rows.length, 300), { cache: "no-store" });
    loadingMore.current = false;
    if (!r.ok) return;
    const j = await r.json();
    loaded.current = view.rows.length + j.rows.length;
    setView((v) => (v ? { ...v, rows: [...v.rows, ...j.rows.filter((x: any) => !v.rows.some((y) => y.id === x.id))] } : v));
  }
  // Drawing only the rows on screen keeps 50,000 rows smooth.
  const ROW_H = rowH === "short" ? 33 : rowH === "tall" ? 73 : 41;
  const [scroll, setScroll] = useState({ top: 0, h: 900 });
  // The Assistant opens when you ask: closed by default once a table has rows; an empty table opens on it.
  useEffect(() => { loadTable(); }, [loadTable]);
  useEffect(() => { if (view && view.total_rows === 0 && !shell) setPanel(true); }, [view?.total_rows === 0]); // eslint-disable-line react-hooks/exhaustive-deps
  const running = !!view?.runs.some((r) => r.status === "running");
  useEffect(() => { if (!live && !running) return; return adaptivePoll(loadTable, { fast: running ? 1200 : 5000, busy: () => running }).stop; }, [loadTable, running, live]);
  // Imported from Find or a CSV: "✓ Imported 25 records".
  useEffect(() => { if (typeof window === "undefined") return; const u = new URL(window.location.href); const n = u.searchParams.get("imported"); if (n === "0") { u.searchParams.delete("imported"); window.history.replaceState(null, "", u.toString()); } else if (n) { toast(`Imported ${plural(Number(n), "record")}`); u.searchParams.delete("imported"); window.history.replaceState(window.history.state, "", u.toString()); } }, []);
  // When a run finishes (even between two polls) the report lands in the panel: reload it and open the panel.
  const runKey = view?.runs[0] ? `${view.runs[0].id}:${view.runs[0].status}` : null;
  const [reportKey, setReportKey] = useState<string | null>(null);
  useEffect(() => {
    if (runKey?.endsWith(":done") && lastRun.current !== null && lastRun.current !== runKey) { setReportKey(runKey); openPanel(true); }
    if (runKey) lastRun.current = runKey;
  }, [runKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!menu) return; const close = () => setMenu(null); addEventListener("click", close); return () => removeEventListener("click", close); }, [menu]);

  function openPanel(open: boolean) { if (embed) return; setPanel(open); }
  async function run(keys: string[], opts: { only_missing?: boolean; row_ids?: string[] } = {}) {
    setErr(null);
    const n = opts.row_ids?.length ?? view?.total_rows ?? 0;
    toast(`Queueing ${plural(n, "row")}…`, "info");
    const { ok, j } = await busy(() => post(`/api/outbound/runs`, { table_id: tableId, column_keys: keys, ...opts }));
    if (!ok) setErr(j.error);
    else if (j.total === 0) toast("Every row already has a result. Use Run column › Overwrite to run them again.", "info");
    else toast(`Queued ${plural(n, "row")}`);
    loadTable();
  }
  function clientAction(a: Action) {
    if (a.id === "send") setReview("all");
    else if (a.id.startsWith("filter:")) setFilter(a.id.split(":")[1]);
  }
  function askAI(text: string) { setSel(null); setEnrich(null); setColPanel(null); if (embed) return embed.onAsk(text); openPanel(true); setPrefill({ text, n: Date.now() }); }
  function sayAI(text: string) { setSel(null); setEnrich(null); setColPanel(null); openPanel(true); setSay({ text, n: Date.now() }); }
  function openEnrich() { setSel(null); setColPanel(null); setEnrich([...checked]); openPanel(true); }
  function openCol(p: NonNullable<typeof colPanel>) { setSel(null); setEnrich(null); if (p.mode !== "coverage") setIdFilter(null); setColPanel(p); openPanel(true); }
  useEffect(() => { const c = embed?.command; if (!c) return; if (c.filter) setFilter(c.filter); if (c.review) setReview("all"); }, [embed?.command?.n]); // eslint-disable-line react-hooks/exhaustive-deps
  // Deleting asks on the page, not in a browser pop-up.
  const [confirmDel, setConfirmDel] = useState<{ title: string; text: string; label: string; run: () => Promise<void> } | null>(null);
  function deleteColumn(c: Column) {
    setConfirmDel({ title: `Delete the ${c.name} column?`, text: "Its values go from every row. Other columns stay.", label: "Delete column", run: () => reallyDeleteColumn(c) });
  }
  async function reallyDeleteColumn(c: Column) {
    const { ok, j } = await post(`/api/outbound/columns`, { table_id: tableId, key: c.key }, "DELETE");
    if (!ok) setErr(j.error);
    loadTable();
  }
  async function archiveRows(restore: boolean) {
    const ids = [...checked];
    await post("/api/outbound/tableops", { action: "archive_rows", table_id: tableId, row_ids: ids, ...(restore ? { restore: true } : {}) });
    record({ label: `${restore ? "restored" : "archived"} ${ids.length} ${ids.length === 1 ? "row" : "rows"}`, undo: async () => { await post("/api/outbound/tableops", { action: "archive_rows", table_id: tableId, row_ids: ids, ...(restore ? {} : { restore: true }) }); }, redo: async () => { await post("/api/outbound/tableops", { action: "archive_rows", table_id: tableId, row_ids: ids, ...(restore ? { restore: true } : {}) }); } });
    setChecked(new Set()); loadTable();
  }
  function deleteRows() {
    const n = checked.size;
    setConfirmDel({ title: `Delete ${n} row${n > 1 ? "s" : ""}?`, text: "They go from this table. Anything already saved to Accounts and People stays.", label: `Delete ${n} row${n > 1 ? "s" : ""}`, run: reallyDeleteRows });
  }
  async function reallyDeleteRows() {
    const gone = (view?.rows ?? []).filter((r) => checked.has(r.id)).map((r) => Object.fromEntries(cols.filter((c) => c.kind === "input").map((c) => [c.key, r.cells[c.key]?.status === "done" ? r.cells[c.key].data ?? r.cells[c.key].display : ""]).filter(([, v]) => v !== "" && v !== null && v !== undefined)));
    await post(`/api/outbound/rows`, { table_id: tableId, row_ids: [...checked] }, "DELETE");
    let back: string[] = [];
    record({ label: `deleted ${gone.length} ${gone.length === 1 ? "row" : "rows"} (found values need re-running)`,
      undo: async () => { const before = new Set((view?.rows ?? []).map((r) => r.id)); await post("/api/outbound/tableops", { action: "add_rows", table_id: tableId, rows: gone }); const j = await (await fetch(`/api/outbound/tables/${tableId}`, { cache: "no-store" })).json(); back = (j.rows ?? []).map((r: any) => r.id).filter((id: string) => !before.has(id)); },
      redo: async () => { if (back.length) await post(`/api/outbound/rows`, { table_id: tableId, row_ids: back }, "DELETE"); } });
    setChecked(new Set()); loadTable();
  }
  /** Download what's shown: the filtered, searched and sorted rows and the visible columns, or the
   *  selected rows. A big table fetches every matching row from the server first. */
  async function exportCsv(only?: Set<string>, as: "csv" | "xlsx" = "csv") {
    if (!view) return;
    let list = only?.size ? rowsRef.current.filter((r) => only.has(r.id)) : rowsRef.current;
    let total = list.length;
    if (big.current && !only?.size) {
      // Every matching row, however many; a page that can't be read stops the download (never a short file).
      total = Number((view as any).matching ?? view.total_rows);
      setNote(`Preparing ${Number(total).toLocaleString("en-US")} rows…`);
      try { list = await fetchAllRows<View["rows"][number]>(async (o, l) => { const r = await fetch(pageUrl(o, l), { cache: "no-store" }); return r.ok ? r.json() : null; }, total); }
      catch (e) { setNote(null); setErr(e instanceof PartialExport ? `Nothing downloaded: ${e.message}. Try again.` : "Nothing downloaded · try again."); return; }
    }
    const colsOut = shownRef.current;
    const header = colsOut.map((c) => c.name), body = list.map((r) => colsOut.map((c) => { const x = r.cells[c.key]; return x?.status === "done" ? (c.kind === "waterfall" ? x.data?.email ?? x.display : x.display) : ""; }));
    if (as === "xlsx") downloadXlsx(view.table.name || "table", header, body).catch((e) => setErr(String(e?.message ?? e)));
    else downloadCsv(view.table.name || "table", header, body);
    setNote(list.length < total ? `Downloaded ${list.length.toLocaleString("en-US")} of ${total.toLocaleString("en-US")} rows (the table changed while downloading) · ${colsOut.length} columns`
      : `Downloaded ${list.length.toLocaleString("en-US")} ${list.length === 1 ? "row" : "rows"} · ${colsOut.length} columns`);
  }

  async function stopRuns() { await busy(() => post(`/api/outbound/runs`, { table_id: tableId }, "DELETE")); loadTable(); }
  async function setAutoRun(on: boolean) { const { ok, j } = await busy(() => post(`/api/outbound/columns`, { action: "auto_run", table_id: tableId, on })); if (!ok) setErr(j.error); loadTable(); }

  const cols = view?.columns ?? [];
  const page = !embed && !guide;   // the table's own page, Accounts/People and ABM tables: the full-screen workspace
  // One table everywhere: a play's records and Accounts that fit get the same toolbar
  // and status bar as every other table, with All / Fit / Unsure as the only quick chips.
  const clay = page || !!embed;
  const fitCol = cols.find((c) => c.kind === "judge");
  const emailCol = cols.find((c) => c.kind === "waterfall");
  // Review & send also opens on a plain Email column (an imported file), not only a found one.
  const canSend = !!emailCol || cols.some((c) => c.kind === "input" && /^(work_)?e_?mail(_address)?$/.test(c.key));
  const anySent = !!view && Object.keys(view.sent).length > 0;
  // List score: Outbound tables only (ABM tables have their own steps).
  const scoreOn = !embed && !String(shell?.steps ?? "").startsWith("abm") && (view?.total_rows ?? 0) > 0;
  const ls = useListScore(tableId, scoreOn, `${view?.total_rows}|${runKey}|${cols.length}|${viewsKey}`);
  // From a play's canvas: /outbound/t/<id>#col-<key> scrolls to that column and opens its coverage.
  const jumped = useRef(false);
  useEffect(() => {
    if (jumped.current || !view || typeof window === "undefined") return;
    const k = window.location.hash.match(/^#col-(\w+)$/)?.[1];
    if (!k || !view.columns.some((c) => c.key === k)) return;
    jumped.current = true;
    requestAnimationFrame(() => document.getElementById(`col-${k}`)?.scrollIntoView({ inline: "center", block: "nearest" }));
    openCol({ mode: "coverage", key: k });
  }, [view]); // eslint-disable-line react-hooks/exhaustive-deps
  const fixer = useFix(tableId, { segments: () => { setReview(null); setSegs(true); }, add: (item) => { setReview(null); openCol({ mode: "add", item }); }, done: () => { loadTable(); ls.reload(); } });
  const shown = useMemo(() => cols.filter((c) => !vs.hidden.includes(c.key)), [cols, vs.hidden]);
  const busyCols = useMemo(() => new Set((view?.rows ?? []).flatMap((r) => Object.entries(r.cells).filter(([, x]) => x.status === "queued" || x.status === "running").map(([k]) => k))), [view]);
  const colBusy = (k: string) => busyCols.has(k);
  // Column widths: drag a header's edge; double-click it to fit the longest value. Kept on the table.
  const [preview, setPreview] = useState<{ name: string; values: Record<string, string> } | null>(null);
  const [wDrag, setWDrag] = useState<Record<string, number>>({});
  const savedW: Record<string, number> = view?.table.brief?.col_widths ?? {};
  const widthOf = (c: { key: string; kind: string }) => wDrag[c.key] ?? savedW[c.key] ?? WIDTH[c.key] ?? KIND_WIDTH[c.kind] ?? 180;
  const numW = Number((view as any)?.matching ?? view?.rows.length ?? 0) >= 10000 ? 56 : Number((view as any)?.matching ?? view?.rows.length ?? 0) >= 1000 ? 48 : 40;
  const template = useMemo(() => `36px ${numW}px ` + shown.map((c) => `${widthOf(c)}px`).join(" ") + (preview ? " 200px" : "") + (anySent ? " 220px" : "") + (findHooks ? " 150px" : "") + (!embed ? " 170px" : ""), [shown, anySent, !!findHooks, !!embed, wDrag, JSON.stringify(savedW), !!preview, numW]); // eslint-disable-line react-hooks/exhaustive-deps
  const saveWidth = (key: string, width: number) => { setWDrag((d) => ({ ...d, [key]: width })); if (!embed) post("/api/outbound/tableops", { action: "col_width", table_id: tableId, key, width }); };
  const startResize = (e: React.MouseEvent, c: { key: string; kind: string }) => {
    e.preventDefault(); e.stopPropagation();
    const x0 = e.clientX, w0 = widthOf(c); let w = w0;
    document.body.classList.add("tb-resizing");
    const mv = (ev: MouseEvent) => { w = Math.max(60, Math.min(900, w0 + ev.clientX - x0)); setWDrag((d) => ({ ...d, [c.key]: w })); };
    const up = () => { window.removeEventListener("mousemove", mv); window.removeEventListener("mouseup", up); document.body.classList.remove("tb-resizing"); if (w !== w0) saveWidth(c.key, w); };
    window.addEventListener("mousemove", mv); window.addEventListener("mouseup", up);
  };
  const fitWidth = (ci: number, c: { key: string; kind: string }) => {
    const grid = document.querySelector(".pl-grid"); if (!grid) return;
    let w = 80;
    grid.querySelectorAll(":scope > .pl-row").forEach((row) => { const cell = row.children[ci + 2] as HTMLElement | undefined; if (!cell) return; const inner = (cell.querySelector(".v") as HTMLElement | null) ?? cell; w = Math.max(w, inner.scrollWidth + 28); });
    saveWidth(c.key, Math.min(600, Math.round(w)));
  };
  // Drag a column by its header, a row by its number.
  useEffect(() => { if (!preview) return; const g = document.querySelector(".pl-gridwrap") as HTMLElement | null; const h = document.querySelector(".pl-h.tb-preview") as HTMLElement | null; if (g && h) g.scrollTo({ left: Math.max(0, h.offsetLeft - g.clientWidth + h.offsetWidth + 40), behavior: "smooth" }); }, [!!preview]); // eslint-disable-line react-hooks/exhaustive-deps
  const [dragCol, setDragCol] = useState<string | null>(null);
  const [dropCol, setDropCol] = useState<{ key: string; side: "l" | "r" } | null>(null);
  const [dragRow, setDragRow] = useState<string | null>(null);
  const [dropRow, setDropRow] = useState<{ id: string; side: "t" | "b" } | null>(null);
  const dropColumn = async (target: string, side: "l" | "r") => {
    const from = dragCol; setDragCol(null); setDropCol(null);
    if (!from || from === target) return;
    const order = cols.map((c) => c.key); const ti = order.indexOf(target);
    const before = side === "l" ? target : order.slice(ti + 1).find((k) => k !== from) ?? null;
    if (before === from) return;
    const { ok, j } = await post("/api/outbound/tableops", { action: "move_column", table_id: tableId, key: from, before });
    if (!ok) setErr(j.error); loadTable();
  };
  const sortedView = !!(vs.sort || vs.sorts?.length);
  const dropRowAt = async (target: string, side: "t" | "b") => {
    const from = dragRow; setDragRow(null); setDropRow(null);
    if (!from || from === target) return;
    const ti = rows.findIndex((r) => r.id === target);
    const before = side === "t" ? target : rows.slice(ti + 1).find((r) => r.id !== from)?.id ?? null;
    if (before === from) return;
    const { ok, j } = await post("/api/outbound/tableops", { action: "move_row", table_id: tableId, row_id: from, before });
    if (!ok) setErr(j.error); loadTable();
  };
  const parentId: string | undefined = view?.table.brief?.parent_table;
  const linked = useMemo(() => {
    const root = parentId ?? tableId;
    const kids = (parentId ? Object.keys(names).filter((id) => id !== parentId && names[id]?.startsWith(`${names[parentId] ?? "\u0000"} · `)) : cols.map((c) => c.config?.spawn?.table_id).filter(Boolean)) as string[];
    const ids = [...new Set([root, ...kids, tableId])].filter((id) => names[id]);
    return ids.length > 1 ? ids.map((id) => ({ id, name: id === root ? names[id] : names[id].replace(`${names[root]} · `, "") })) : [];
  }, [names, parentId, tableId, cols]);
  useEffect(() => {
    if (!page) return;
    const k = (e: KeyboardEvent) => { const t = e.target as HTMLElement; if (e.key.toLowerCase() === "n" && !e.metaKey && !e.ctrlKey && !e.altKey && !/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) && !t.isContentEditable && !document.querySelector(".modal, [role=dialog]")) { e.preventDefault(); addBlankRows(1); } };
    addEventListener("keydown", k); return () => removeEventListener("keydown", k);
  }, [page]); // eslint-disable-line react-hooks/exhaustive-deps
  const runnable = cols.filter((c) => c.kind !== "input" && c.kind !== "action").map((c) => c.key);
  const autoOn = !!(view?.table.brief?.auto_run ?? cols.some((c) => c.kind !== "input" && c.config?.auto_run));
  const ADD_ITEMS: [string, string, string | undefined][] = [["sparkles", "Use AI", "ai"], ["layers", "Recipes", "__recipes"], ["waterfall", "Waterfall", "work_email"], ["sigma", "Formula", "formula"], ["merge", "Merge columns", "merge"]];
  const FILTERS: [string, string, (r: View["rows"][number]) => boolean][] = [
    ["all", "All", (r) => !r.archived],
    ...(fitCol ? [["fit", "Fit", (r) => r.cells[fitCol.key]?.data?.verdict === "keep"], ["unsure", "Unsure", (r) => r.cells[fitCol.key]?.data?.verdict === "unsure"]] as [string, string, (r: View["rows"][number]) => boolean][] : []),
    ...(emailCol ? [["email", "Has email", (r) => r.cells[emailCol.key]?.status === "done"], ["noemail", "No email found", (r) => r.cells[emailCol.key]?.status === "no_result"]] as [string, string, (r: View["rows"][number]) => boolean][] : []),
    ["hold", "On hold", (r) => !r.archived && Object.values(r.cells).some((c) => c.status === "on_hold")],
    ["errors", "Errored rows", (r) => !r.archived && Object.values(r.cells).some((c) => c.status === "error")],
    ["full", "Fully enriched rows", (r) => !r.archived && runnable.length > 0 && runnable.every((k) => r.cells[k]?.status === "done")],
    ["partial", "Missing values", (r) => !r.archived && runnable.some((k) => r.cells[k]?.status !== "done")],
    ...((view?.archived_rows ?? 0) > 0 || view?.rows.some((r) => r.archived) ? [["archived", "Archived", (r) => !!r.archived]] as [string, string, (r: View["rows"][number]) => boolean][] : []),
    ...(anySent ? [["sent", "Sent", (r) => !!view?.sent[r.id]]] as [string, string, (r: View["rows"][number]) => boolean][] : []),
    ...(findHooks ? [["kept", "Kept", (r) => findHooks.decisions[r.id] === "keep"], ["skipped", "Skipped", (r) => findHooks.decisions[r.id] === "skip"]] as [string, string, (r: View["rows"][number]) => boolean][] : []),
  ];
  // A big table's filter, sort and search go to the server (a short pause after typing).
  useEffect(() => {
    qref.current = { filters: vs.filters, sort: vs.sort, sorts: vs.sorts, q: find.trim(), ids: idFilter?.ids, archived: filter === "archived" };
    if (!big.current) return;
    const t = setTimeout(() => { loaded.current = 200; loadTable(); }, 300);
    return () => clearTimeout(t);
  }, [JSON.stringify(vs.filters), JSON.stringify(vs.sort), JSON.stringify(vs.sorts), find, idFilter?.label, filter === "archived"]); // eslint-disable-line react-hooks/exhaustive-deps
  const rowsRef = useRef<View["rows"]>([]); const shownRef = useRef<Column[]>([]);
  const rows = useMemo(() => {
    const test = FILTERS.find((f) => f[0] === filter)?.[2] ?? (() => true);
    if (big.current) return (view?.rows ?? []).filter((r) => test(r));
    const f = find.trim().toLowerCase();
    const ids = idFilter ? new Set(idFilter.ids) : null;
    const out = (view?.rows ?? []).filter((r) => (!ids || ids.has(r.id)) && test(r) && passes(vs, r.cells) && (!f || Object.values(r.cells).some((c) => String(c.display).toLowerCase().includes(f))));
    const by = sorter(vs);
    return by ? [...out].sort((a, b) => by(a.cells, b.cells, a, b)) : out;
  }, [view, find, filter, findHooks?.decisions, idFilter, vs]); // eslint-disable-line react-hooks/exhaustive-deps
  rowsRef.current = rows; shownRef.current = shown;
  // 50,000 rows: the scrollbar spans every matching row. Rows load from the top as you scroll; a jump
  // far past them (dragging the scrollbar) loads the 300 rows around where you landed.
  const [jump, setJump] = useState<{ offset: number; rows: typeof rows } | null>(null);
  useEffect(() => { setJump(null); }, [view?.rows.length === 0, (view as any)?.matching]); // eslint-disable-line react-hooks/exhaustive-deps
  const total: number = big.current ? Math.max(rows.length, Number((view as any)?.matching ?? rows.length)) : rows.length;
  const winFirst = Math.max(0, Math.floor(scroll.top / ROW_H) - 20), winLast = Math.min(total, Math.floor((scroll.top + scroll.h) / ROW_H) + 20);
  const win: { start: number; list: typeof rows } = winFirst < rows.length || !big.current ? { start: winFirst, list: rows.slice(winFirst, winLast) }
    : jump && winFirst >= jump.offset && winFirst < jump.offset + jump.rows.length ? { start: winFirst, list: jump.rows.slice(winFirst - jump.offset, winLast - jump.offset) } : { start: winFirst, list: [] };
  const jumpAt = useRef(-1);
  useEffect(() => {
    if (!big.current || winFirst < rows.length || win.list.length) return;
    const t = setTimeout(async () => { const off = Math.max(0, winFirst - 100); if (jumpAt.current === off) return; jumpAt.current = off; const r = await fetch(pageUrl(off, 300), { cache: "no-store" }); if (r.ok) { const j = await r.json(); setJump({ offset: off, rows: j.rows ?? [] }); } }, 150);
    return () => clearTimeout(t);
  }, [winFirst, rows.length, win.list.length]); // eslint-disable-line react-hooks/exhaustive-deps
  const brief = view?.table.brief ?? {};
  // A big Find import fills this table in the background: the count and a bar while it runs; a toast when done.
  const imp: { want: number; got?: number; status: string } | undefined = view?.table.brief?.import;
  const impWas = useRef<string | undefined>(undefined);
  useEffect(() => { if (imp?.status !== "running") return; return everyVisible(loadTable, 2500); }, [imp?.status, loadTable]);
  useEffect(() => { if (impWas.current === "running" && imp?.status === "done") toast(`Imported ${plural(Number(imp.got ?? 0), "record")}`); impWas.current = imp?.status; }, [imp?.status]); // eslint-disable-line react-hooks/exhaustive-deps
  // Who the table looks for, as one quiet line under the title.
  const crit = embed ? [] : [brief.employees_min !== undefined && `${brief.employees_min}–${brief.employees_max >= 100000 ? "any" : brief.employees_max} employees`, brief.countries?.join(", "), brief.personas?.join(", ")].filter(Boolean) as string[];
  const selCell = sel && view ? view.rows.find((r) => r.id === sel.row)?.cells[sel.col.key] : null;
  const title = view?.table.name && view.table.name !== "Untitled table" ? view.table.name : brief.industry ?? "Untitled table";
  const allOn = rows.length > 0 && rows.every((r) => checked.has(r.id));
  const toggle = (id: string) => setChecked((s) => { const n = new Set(s); n.has(id) ? n.delete(id) : n.add(id); return n; });
  const { detail, dedupeModal, segmentsModal, askModal, panelCol, colPanelEl, enrichPanel } = sidePanels({ tableId, embed, view, cols, sel, setSel, selCell, openPanel, loadCounts, loadTable, run, dedupe, setDedupe, segs, setSegs, setViewsKey, setVs, askAI, sayAI, confirmDel, setConfirmDel, colPanel, setColPanel, openCol, setMapped, setPreview, autoOn, exportCsv, idFilter, setIdFilter, enrich, setEnrich, setChecked });
  // In a play (and in Find) the cell's detail and Enrich show in the page's side panel.
  useEffect(() => { if (embed) embed.onSide(colPanelEl ?? enrichPanel ?? detail); }, [sel?.row, sel?.col.key, selCell, enrich, JSON.stringify(colPanel), idFilter?.label, panelCol?.config]); // eslint-disable-line react-hooks/exhaustive-deps
  // The view's changes (filters, sort, hidden columns), as undo steps.
  const applyingVs = useRef(false);
  useEffect(() => {
    const now = JSON.stringify(vs);
    if (lastVs.current === null || applyingVs.current) { lastVs.current = now; applyingVs.current = false; return; }
    const before = lastVs.current; if (before === now) return;
    clearTimeout(vsTimer.current);
    vsTimer.current = setTimeout(() => {
      const was = JSON.parse(before), after = JSON.parse(now);
      record({ label: "changed the view", undo: () => { applyingVs.current = true; setVs(was); }, redo: () => { applyingVs.current = true; setVs(after); } });
      lastVs.current = now;
    }, 600);
  }, [JSON.stringify(vs)]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!page) return;
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement; const typing = /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable;
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === "f") { e.preventDefault(); setSearchOpen(true); setTimeout(() => (document.querySelector('[aria-label="Search rows"]') as HTMLInputElement | null)?.focus(), 30); return; }
      if (mod && e.key.toLowerCase() === "e") { e.preventDefault(); openCol({ mode: "add", item: "__tools" }); return; }
      if (typing || document.querySelector(".modal")) return;
      if (!mod && !e.altKey && e.key.toLowerCase() === "a" && !focusAt) { e.preventDefault(); if (panel && !sel && !colPanel && !enrich) openPanel(false); else { setSel(null); setColPanel(null); setEnrich(null); openPanel(true); } return; }
      if (mod && e.key.toLowerCase() === "z") { e.preventDefault(); if (e.shiftKey) redo(); else undo(); return; }
      if (!focusAt) return;
      const nr = rowsRef.current.length, nc = shownRef.current.length;
      const move = (r: number, c: number) => { const at = { r: Math.max(0, Math.min(nr - 1, r)), c: Math.max(0, Math.min(nc - 1, c)) }; setFocusAt(at); setPop(null); requestAnimationFrame(() => document.querySelector(`[data-cell="${at.r}:${at.c}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" })); };
      if (e.key === "ArrowDown") { e.preventDefault(); move(focusAt.r + 1, focusAt.c); }
      else if (e.key === "ArrowUp") { e.preventDefault(); move(focusAt.r - 1, focusAt.c); }
      else if (e.key === "ArrowRight" || (e.key === "Tab" && !e.shiftKey)) { e.preventDefault(); move(focusAt.r, focusAt.c + 1); }
      else if (e.key === "ArrowLeft" || (e.key === "Tab" && e.shiftKey)) { e.preventDefault(); move(focusAt.r, focusAt.c - 1); }
      else if (e.key === "Enter") { e.preventDefault(); const el = document.querySelector(`[data-cell="${focusAt.r}:${focusAt.c}"]`); const row = rowsRef.current[focusAt.r], col = shownRef.current[focusAt.c]; if (el && row && col) { popAt.current = Date.now(); setPop({ row: row.id, col, rect: el.getBoundingClientRect() }); } }
      else if (mod && e.key.toLowerCase() === "c" && !String(window.getSelection() ?? "")) { const row = rowsRef.current[focusAt.r], col = shownRef.current[focusAt.c]; const v = row?.cells[col?.key ?? ""]; if (v?.status === "done") { navigator.clipboard?.writeText(String(v.display ?? "")); setNote("Copied"); } }
      else if (e.key === "Escape") setFocusAt(null);
    };
    addEventListener("keydown", k); return () => removeEventListener("keydown", k);
  }, [page, focusAt, undos, redos, panel, sel, colPanel, enrich]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!page) return; post("/api/outbound/tableops", { action: "workbook_tabs", table_id: tableId }).then(({ ok, j }) => ok && setTabs(j)); }, [page, tableId, view?.table.name]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    if (!autoScroll || !running) return;
    const i = rows.findIndex((r) => Object.values(r.cells).some((x) => x.status === "running" || x.status === "queued"));
    const g = document.querySelector(".pl-gridwrap") as HTMLElement | null;
    if (i >= 0 && g) g.scrollTo({ top: Math.max(0, i * ROW_H - g.clientHeight / 3), behavior: "smooth" });
  }, [view, autoScroll]); // eslint-disable-line react-hooks/exhaustive-deps
  const step = !view || view.total_rows === 0 ? (talk.pending === "propose_plan" ? 1 : 0) : running ? 2 : 3;

  return {
    ADD_ITEMS, addBlankRows, allOn, anySent, archiveRows, ask, askAI, askModal, autoOn, autoScroll, back, big, busy, checked, clay,
    clientAction, colBusy, colDlg, colPanel, colPanelEl, cols, crit, dedupeModal, deleteColumn, deleteRows, depGraph, detail, dragCol,
    dragRow, dragTab, dropCol, dropColumn, dropRow, dropRowAt, edited, emailCol, canSend, embed, enrich, enrichPanel, err, exportCsv, filter,
    FILTERS, find, findHooks, fitCol, fitWidth, fixer, focusAt, fullOf, guide, idFilter, imp, keepPref, linked, live, loadCounts, loadMore,
    loadTable, ls, mapped, menu, modal, moreRows, naming, note, openCol, openEnrich, openFilter, openPanel, overview, page, panel,
    parentId, pickRowH, pop, popAt, prefill, preset, preview, record, redo, redos, reportKey, review, router, ROW_H, rowH, rows, run,
    runDlg, runnable, running, saveDlg, saving, say, sayAI, sbox, schedOpen, scoreOn, searchOpen, segmentsModal, sel, setAutoRun,
    setAutoScroll, setChecked, setColDlg, setColPanel, setConfirmDel, setDedupe, setDepGraph, setDragCol, setDragRow, setDragTab,
    setDropCol, setDropRow, setEnrich, setErr, setFilter, setFind, setFocusAt, setFullOf, setIdFilter, setLive, setMenu, setModal,
    setMoreRows, setNaming, setNote, setOpenFilter, setOverview, setPop, setPreset, setReportKey, setReview, setRunDlg, setSaveDlg,
    setSbox, setSchedOpen, setScroll, setSearchOpen, setSegs, setSel, setStatusDetail, setTabs, setTalk, setVs, setWfOpen, shell, shown,
    sortedView, startResize, statusDetail, step, stopRuns, tableId, tabs, talk, talkCounts, template, threadId, title, toggle, total, undo,
    undos, view, viewsKey, vs, wfOpen, win, winFirst, winLast
  };
}
export type TableState = ReturnType<typeof usePipelineTable>;
