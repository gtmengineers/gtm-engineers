"use client";
import { t, tn, tx } from "@/lib/i18n";
// Outbound's lists and tables on a real company's own data, in the new look. Same server routes as
// the old screens: the lists = app/outbound/tables (GET /api/outbound/tables, POST /api/outbound/tables/manage); a table
// = app/outbound/t/[id] (GET /api/outbound/tables/[id], each column's price first with POST /api/outbound/columns
// estimate, then run; Stop = DELETE /api/outbound/runs); Find = app/outbound/find (POST /api/outbound/search: count is
// free, import shows its price first); Import = POST /api/outbound/import. Cells run on the worker's run_cell task.
// Only for a signed-in company (live-resolve.tsx): the demo keeps its own views.
import { useEffect, useMemo, useState } from "react";
import { ConfirmButton, DataTable, EmptyState, Status, useFrame, type Column } from "@/components/agent-ui/kit";
import { Group, LoadFailed, Primary, Row } from "@/components/agent-frame/ui";
import { PanelTitle } from "./ui";
import { RiFolder3Line, RiSearchLine, RiUploadCloud2Line } from "@remixicon/react";
import { cents } from "@/lib/money";
import { downloadCsv, readSpreadsheet } from "@/lib/csv";
import { day, getJson, input, Loading, Note, nf, plural, Problem, send, useGet } from "./live-bits";

/* ================================================================ Lists */

type TableRow = { id: string; name: string; row_count: number; active: boolean; updated_at: string | null; last_run: string | null; play_name?: string | null; deleted_at?: string | null; favorite?: boolean };
type Tables = { own: TableRow[]; trash: TableRow[]; runs: TableRow[] };

export function LiveLists() {
  const { openArtifact } = useFrame();
  const [poll, setPoll] = useState(0);
  const { d, err, load } = useGet<Tables>("/api/outbound/tables", poll);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  const running = !!d?.own.some((t) => t.active);
  useEffect(() => setPoll(running ? 4000 : 0), [running]);
  const act = async (id: string, action: string, extra: Record<string, unknown> = {}) => {
    setBusy(id); setProblem("");
    const r = await send("/api/outbound/tables/manage", { id, action, ...extra });
    if (!r.ok) setProblem(r.error); else { setRenaming(null); await load(); }
    setBusy(null);
  };
  if (!d) return err ? <LoadFailed what={t("your lists")} onRetry={() => void load()} /> : <Loading />;
  const actions = <div className="flex flex-wrap gap-2"><Primary label={t("Find leads")} onClick={() => openArtifact("find")} /><Primary label={t("Import a list")} variant="secondary" onClick={() => openArtifact("import")} /><Primary label={t("Plan a list")} variant="ghost" onClick={() => openArtifact("plan")} /></div>;
  if (!d.own.length && !d.runs.length && !d.trash.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Lists")} right={actions} /><EmptyState icon={RiFolder3Line} title={t("No lists yet")} hint={t("Find people or companies, or import a spreadsheet.")} /></div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Lists")} sub={`${tn(d.own.length, "{count} list", "{count} lists")} · ${tn(d.own.reduce((a, t) => a + t.row_count, 0), "{count} row", "{count} rows")}`} right={actions} />
      <Problem text={problem} />
      {d.own.length > 0 && (
        <Group title={t("Your lists")}>
          {d.own.map((textValue) => renaming === textValue.id ? (
            <Row key={textValue.id} label={<input aria-label={t("List name")} autoFocus className={`${input} w-full`} value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") void act(textValue.id, "rename", { name }); if (e.key === "Escape") setRenaming(null); }} />}>
              <Primary busy={busy === textValue.id} label={busy === textValue.id ? t("Saving…") : t("Save name")} variant="secondary" compact onClick={() => void act(textValue.id, "rename", { name })} />
            </Row>
          ) : (
            <Row key={textValue.id} label={<button type="button" className="cursor-pointer text-start hover:underline" onClick={() => openArtifact(`list:${textValue.id}`)}>{textValue.name}</button>}
              sub={<span className="tabular-nums">{tn(textValue.row_count, "{count} row", "{count} rows")}{textValue.updated_at ? ` · ${day(textValue.updated_at)}` : ""}</span>}
              value={textValue.active ? <Status size="sm" tone="blue">{t("Running")}</Status> : undefined}>
              <span className="flex gap-1">
                <Primary label={t("Rename")} variant="ghost" onClick={() => { setRenaming(textValue.id); setName(textValue.name); }} />
                <Primary busy={busy === textValue.id} label={busy === textValue.id ? t("Moving…") : t("Move to trash")} variant="ghost" onClick={() => void act(textValue.id, "trash")} />
              </span>
            </Row>
          ))}
        </Group>
      )}
      {d.runs.length > 0 && (
        <Group title={t("From plays")}>
          {d.runs.map((textValue) => <Row key={textValue.id} onClick={() => openArtifact(`list:${textValue.id}`)} label={textValue.play_name ?? textValue.name} sub={<span className="tabular-nums">{tn(textValue.row_count, "{count} row", "{count} rows")} · {day(textValue.last_run ?? textValue.updated_at)}</span>} value={textValue.active ? <Status size="sm" tone="blue">{t("Running")}</Status> : undefined} />)}
        </Group>
      )}
      {d.trash.length > 0 && (
        <Group title={t("Trash")} action={<span className="text-body-2-regular text-text-tertiary">{t("Kept 30 days")}</span>}>
          {d.trash.map((textValue) => <Row key={textValue.id} label={textValue.name} sub={t("{value} · trashed {value2}", { value: tn(textValue.row_count, "{count} row", "{count} rows"), value2: day(textValue.deleted_at) })}><Primary busy={busy === textValue.id} label={busy === textValue.id ? t("Restoring…") : t("Restore")} variant="ghost" onClick={() => void act(textValue.id, "restore")} /></Row>)}
        </Group>
      )}
    </div>
  );
}

/* ================================================================ One table */

type Cell = { status: string; display: string; error?: string | null; data?: any };
type Col = { id: string; key: string; name: string; kind: string; config?: any };
type View = { table: { id: string; name: string }; columns: Col[]; rows: { id: string; cells: Record<string, Cell> }[]; total_rows: number; labels?: Record<string, string>; sent?: Record<string, unknown> };
type Est = { rows: number; up: number; usual: number; free: boolean; approved?: number };
const RUNNABLE = (c: Col) => c.kind !== "input";
const host = (u: unknown) => { try { return new URL(String(u)).host; } catch { return t("a web address"); } };
const fieldNames = (f: Record<string, unknown> | undefined) => Object.entries(f ?? {}).filter(([, v]) => v).map(([k]) => k.replace(/_/g, " ")).join(", ");
/** What an action column sends, and where, in words (the confirm before it runs). Null = nothing leaves the app. */
export function actionSummary(c: Col): string | null {
  const x = c.config ?? {};
  const app = (a: unknown) => String(a ?? "").replace(/^./, (m) => m.toUpperCase());
  switch (x.action) {
    case "crm": return t("each row's {value1} to {value2} ({value3})", { value1: fieldNames(x.fields) || t("contact"), value2: x.app === "salesforce" ? "Salesforce" : "HubSpot", value3: x.mode === "create" ? t("new contacts only") : t("create or update contacts") });
    case "slack": return t("one Slack message per row to {value1}", { value1: x.channel || "#general" });
    case "webhook": return t("each row ({value1}) to {value2}", { value1: x.payload && Object.keys(x.payload).length ? Object.keys(x.payload).join(", ") : t("every column"), value2: host(x.url) });
    case "http": return t("a {value1} call per row to {value2}", { value1: x.method === "POST" ? "POST" : "GET", value2: host(x.url) });
    case "app": return t("{value1} in {value2} once per row ({value3})", { value1: x.tool, value2: app(x.app), value3: Object.keys(x.args ?? {}).join(", ") || t("no fields") });
    case "hubspot": return t("each row's {value1} to HubSpot ({value2})", { value1: fieldNames(x.fields) || t("details"), value2: x.what === "deal" ? t("a deal") : x.what === "list" ? t("a contact list") : x.what === "find" ? t("look up the contact") : t("the company") });
    case "lead": return t("each row's email to {value1} ({value2})", { value1: x.app === "smartlead" ? "Smartlead" : "Instantly", value2: x.what === "update" ? t("update the lead's details") : x.what === "remove" ? t("remove from the campaign") : t("look the lead up") });
    case "own": return t("each row's {value1} to {value2}{value3}", { value1: fieldNames(x.fields) || t("details"), value2: app(x.app), value3: x.target?.name ? ` (${x.target.name})` : "" });
    case "sequencer": return t("each row's {value1} to the {value2} campaign {value3}", { value1: fieldNames(x.fields) || "contact", value2: x.app === "smartlead" ? "Smartlead" : "Instantly", value3: x.campaign?.name || "" }).trim();
    default: return null; // write_table, audience, archive: stay in the app
  }
}
const busyCell = (c?: Cell) => !!c && (c.status === "queued" || c.status === "running");

function CellText({ c }: { c?: Cell }) {
  if (!c) return <span className="text-text-tertiary">–</span>;
  if (busyCell(c)) return <span className="text-text-tertiary">{t("Running…")}</span>;
  if (c.status === "error") return <Status tone="amber" size="sm"><span title={c.error ?? ""}>{t("Error")}</span></Status>;
  if (c.status === "no_result") return <span className="text-text-tertiary" title={t("Nothing found")}>{t("Not found")}</span>;
  if (c.status === "skipped") return <span className="text-text-tertiary" title={c.display || t("Skipped by the column's condition")}>{t("Skipped")}</span>;
  return <span className="line-clamp-2 break-words" title={c.display}>{c.display || "–"}</span>;
}

/** Each runnable column's price for the rows without an answer (the old Run column dialog's numbers). */
function useEstimates(tableId: string, cols: Col[]) {
  const [est, setEst] = useState<Record<string, Est>>({});
  const keys = cols.filter(RUNNABLE).map((c) => c.key).join(",");
  useEffect(() => {
    let off = false;
    void (async () => {
      const out: Record<string, Est> = {};
      for (const key of keys ? keys.split(",") : []) { const r = await send("/api/outbound/columns", { action: "estimate", table_id: tableId, key }); if (r.ok && r.j?.all) out[key] = { ...r.j.all, ...(typeof r.j.approved === "number" ? { approved: r.j.approved } : {}) }; }
      if (!off) setEst(out);
    })();
    return () => { off = true; };
  }, [tableId, keys]);
  return est;
}
const priceOf = (e?: Est) => (!e ? undefined : e.free || e.up === 0 ? undefined : e.usual && e.usual < e.up ? t("usually {value1}", { value1: cents(e.usual) }) : t("up to {value1}", { value1: cents(e.up) }));

export function LiveTable({ id }: { id: string }) {
  const { openArtifact } = useFrame();
  const [poll, setPoll] = useState(0);
  const { d, err, load } = useGet<View>(`/api/outbound/tables/${id}`, poll);
  const running = useMemo(() => (d?.rows ?? []).reduce((n, r) => n + Object.values(r.cells).filter(busyCell).length, 0), [d]);
  useEffect(() => setPoll(running ? 3000 : 0), [running]);
  const est = useEstimates(id, d?.columns ?? []);
  const [busy, setBusy] = useState<string | null>(null);
  const [problem, setProblem] = useState(""); const [done, setDone] = useState("");
  const run = async (c: Col) => {
    // An action sends rows out: say exactly what goes where first (a push to a sending tool only takes rows approved in Drafts).
    if (c.kind === "action" && !c.config?.approved_only) { const what = actionSummary(c); const n = est[c.key]?.rows ?? 0; if (what && !window.confirm(t("Send {value1}: {what}?", { value1: tn(n, "{count} row", "{count} rows"), what }))) return; }
    setBusy(c.key); setProblem(""); setDone("");
    const r = await send("/api/outbound/columns", { action: "run", table_id: id, key: c.key, which: "all" });
    if (!r.ok) setProblem(r.error); else setDone(r.j?.ran ? t("{value1}: running {value2}", { value1: c.name, value2: tn(r.j.ran, "{count} row", "{count} rows") }) : t("{value1}: every row has an answer", { value1: c.name }));
    setBusy(null); await load();
  };
  const stop = async () => { setBusy("stop"); const r = await send("/api/outbound/runs", { table_id: id }, "DELETE"); if (!r.ok) setProblem(r.error); setBusy(null); await load(); };
  // A column's rename and delete (the old header menu's): delete refuses while another column reads it.
  const [renaming, setRenaming] = useState<string | null>(null); const [newName, setNewName] = useState("");
  const rename = async (c: Col) => { setBusy(`rename:${c.key}`); setProblem(""); const r = await send("/api/outbound/columns", { action: "rename", table_id: id, key: c.key, name: newName }); if (!r.ok) setProblem(r.error); else setRenaming(null); setBusy(null); await load(); };
  const remove = async (c: Col) => { setBusy(`del:${c.key}`); setProblem(""); const r = await send("/api/outbound/columns", { table_id: id, key: c.key }, "DELETE"); if (!r.ok) setProblem(r.error); else setDone(t("{value1} deleted", { value1: c.name })); setBusy(null); await load(); };
  // Row edits (the old table's): type into a cell (a found value typed over is kept and locked), add rows, delete picked rows.
  const [editing, setEditing] = useState<{ row: string; key: string } | null>(null); const [val, setVal] = useState("");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const saveCell = async () => {
    if (!editing) return; const e = editing; setEditing(null);
    const r = await send("/api/outbound/tableops", { action: "set_cell", table_id: id, row_id: e.row, col: e.key, value: val });
    if (!r.ok) setProblem(r.error); await load();
  };
  const addRows = async () => { setBusy("addrows"); setProblem(""); const r = await send("/api/outbound/tableops", { action: "add_rows", table_id: id, n: 1 }); if (!r.ok) setProblem(r.error); setBusy(null); await load(); };
  const deleteRows = async () => {
    setBusy("delrows"); setProblem("");
    const r = await send("/api/outbound/rows", { table_id: id, row_ids: [...picked] }, "DELETE");
    if (!r.ok) setProblem(r.error); else { setDone(t("{value1} deleted", { value1: tn(picked.size, "{count} row", "{count} rows") })); setPicked(new Set()); }
    setBusy(null); await load();
  };
  // Export CSV (the old table's): every row and column, fetched page by page past the first 2,000. A page that fails
  // stops it: nothing downloads as if it were whole; the rows read so far are offered under their own name.
  const [part, setPart] = useState<View["rows"] | null>(null);
  const saveCsv = (rows: View["rows"], name: string) => { if (d) downloadCsv(name, d.columns.map((c) => c.name), rows.map((r) => d.columns.map((c) => { const x = r.cells[c.key]; return x?.status === "done" ? (c.kind === "waterfall" ? x.data?.email ?? x.display : x.display) : ""; }))); };
  const exportCsv = async () => {
    if (!d) return; setBusy("export"); setProblem(""); setDone(""); setPart(null);
    let rows = d.rows; let failed = "";
    if (d.rows.length < d.total_rows) { const all: typeof rows = []; for (let off = 0; off < d.total_rows; off += 500) { const r = await getJson<View>(`/api/outbound/tables/${id}?offset=${off}&limit=500`); if (!r.ok) { failed = r.error; break; } all.push(...r.j.rows); if (r.j.rows.length < 500) break; } rows = all; } // not-a-count: paging the export
    setBusy(null);
    if (failed) { setProblem(t("The download stopped after {value1} of {value2}, so nothing was saved: {value3}", { value1: nf(rows.length), value2: tn(d.total_rows, "{count} row", "{count} rows"), value3: failed })); setPart(rows.length ? rows : null); return; } // not-a-count: rows read so far
    saveCsv(rows, d.table.name || "list"); setDone(t("Downloaded {value1}", { value1: tn(rows.length, "{count} row", "{count} rows") })); // not-a-count: rows in the file just made
  };
  if (!d) return err ? <LoadFailed what={t("this list")} onRetry={() => void load()} /> : <Loading />;
  const cols = d.columns;
  const editable = (c: Col) => c.kind !== "action";
  const cellView = (c: Col, r: { id: string; cells: Record<string, Cell> }) => {
    if (editing?.row === r.id && editing.key === c.key) return <input aria-label={t("{name} value", { name: c.name })} autoFocus className={`${input} w-full`} value={val} onChange={(e) => setVal(e.target.value)} onBlur={() => void saveCell()} onKeyDown={(e) => { if (e.key === "Enter") void saveCell(); if (e.key === "Escape") setEditing(null); }} />;
    const x = r.cells[c.key];
    if (!editable(c) || busyCell(x)) return <CellText c={x} />;
    return <button type="button" title={c.kind === "input" ? t("Edit") : t("Type over it · kept when the column runs again")} className="w-full cursor-text text-start" onClick={() => { setEditing({ row: r.id, key: c.key }); setVal(x?.status === "done" ? x.display : ""); }}><CellText c={x} /></button>;
  };
  const columns: Column<{ id: string; cells: Record<string, Cell> }>[] = [
    { id: "_pick", label: "", cell: (r) => <input type="checkbox" aria-label={t("Pick row")} checked={picked.has(r.id)} onChange={() => { const n = new Set(picked); if (n.has(r.id)) n.delete(r.id); else n.add(r.id); setPicked(n); }} /> },
    ...cols.map((c) => ({ id: c.key, label: c.name, cell: (r: { id: string; cells: Record<string, Cell> }) => cellView(c, r), sort: (r: { id: string; cells: Record<string, Cell> }) => r.cells[c.key]?.display ?? "" })),
  ];
  const filled = (c: Col) => d.rows.filter((r) => r.cells[c.key]?.status === "done").length; // not-a-count: of the rows shown (the note says when that is a first page)
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={d.table.name} sub={<span className="tabular-nums">{tn(d.total_rows, "{count} row", "{count} rows")} · {tn(cols.length, "{count} column", "{count} columns")}{running ? t(" · {value} cells running", { value: nf(running) }) : ""}</span>}
        right={<span className="flex flex-wrap gap-2">{running ? <Primary busy={busy === "stop"} label={busy === "stop" ? t("Stopping…") : t("Stop runs")} variant="secondary" onClick={() => void stop()} /> : <Primary label={t("Add column")} variant="secondary" onClick={() => openArtifact(`column:${id}`)} />}<Primary label={t("Edit segments")} variant="ghost" onClick={() => openArtifact(`segments:${id}`)} /><Primary busy={busy === "export"} label={busy === "export" ? t("Downloading…") : t("Export CSV")} variant="ghost" disabled={!d.rows.length || busy === "export"} onClick={() => void exportCsv()} /></span>} />
      <Problem text={problem} />
      {part && <span><Primary label={t("Download the first {value} as a partial file", { value: tn(part.length, "{count} row", "{count} rows") })} variant="secondary" onClick={() => { saveCsv(part, `${d.table.name || "list"} (partial, first ${part.length} of ${d.total_rows} rows)`); setPart(null); setProblem(""); }} /></span>} {/* not-a-count: rows read so far */}
      {done && <Note>{tx(done)}</Note>}
      {cols.length > 0 && (
        <Group title={t("Columns")} action={<Primary label={t("Add column")} variant="ghost" onClick={() => openArtifact(`column:${id}`)} />}>
          {cols.map((c) => {
            const e = est[c.key]; const left = e?.rows ?? 0;
            if (renaming === c.key) return (
              <Row key={c.key} label={<input aria-label={t("Column name")} autoFocus className={`${input} w-full`} value={newName} onChange={(x) => setNewName(x.target.value)} onKeyDown={(x) => { if (x.key === "Enter") void rename(c); if (x.key === "Escape") setRenaming(null); }} />}>
                <Primary busy={busy === `rename:${c.key}`} label={busy === `rename:${c.key}` ? t("Saving…") : t("Save name")} variant="secondary" compact onClick={() => void rename(c)} />
              </Row>
            );
            return (
              <Row key={c.key} label={c.name} sub={RUNNABLE(c) ? <span className="tabular-nums">{t("{value1} of {value2} filled", { value1: nf(filled(c)), value2: nf(d.rows.length) })}</span> : undefined}> {/* not-a-count: counts the rows this panel shows */}
                <span className="flex flex-wrap items-center justify-end gap-1">
                  {c.kind === "action" ? (c.config?.approved_only ? ((e?.approved ?? 0) > 0 ? <Primary busy={busy === c.key} label={busy === c.key ? t("Starting…") : t("Push {value}", { value: tn(e!.approved!, "{count} approved row", "{count} approved rows") })} title={t("Only rows approved in Drafts go")} variant="secondary" compact disabled={!!busy} onClick={() => void run(c)} /> : <span className="text-body-2-regular text-text-tertiary" title={t("Approve drafts in Drafts first")}>{e ? t("No approved rows") : "…"}</span>)
                    : left > 0 ? <Primary busy={busy === c.key} label={busy === c.key ? t("Starting…") : t("Send {value}", { value: tn(left, "{count} row", "{count} rows") })} title={actionSummary(c) ?? undefined} variant="secondary" compact disabled={!!busy} onClick={() => void run(c)} /> : <span className="text-body-2-regular text-text-tertiary">{e ? t("All sent") : "…"}</span>)
                  : RUNNABLE(c) && (left > 0 ? <Primary busy={busy === c.key} label={busy === c.key ? t("Starting…") : t("Fill {value}", { value: tn(left, "{count} row", "{count} rows") })} price={priceOf(e)} title={e && !e.free && e.up ? t("Up to {value}", { value: cents(e.up) }) : undefined} variant="secondary" compact disabled={!!busy} onClick={() => void run(c)} />
                    : <span className="text-body-2-regular text-text-tertiary">{e ? t("All filled") : "…"}</span>)}
                  {c.config?._form && <Primary label={t("Edit")} variant="ghost" onClick={() => openArtifact(`column:${id}:${c.key}`)} />}
                  <Primary label={t("Rename")} variant="ghost" onClick={() => { setRenaming(c.key); setNewName(c.name); }} />
                  <ConfirmButton label={busy === `del:${c.key}` ? t("Deleting…") : t("Delete column")} question={t("Delete {value1} and its values?", { value1: c.name })} yes={t("Delete")} disabled={!!busy} onConfirm={() => void remove(c)} />
                </span>
              </Row>
            );
          })}
        </Group>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <Primary busy={busy === "addrows"} label={busy === "addrows" ? t("Adding…") : t("Add row")} variant="ghost" disabled={!!busy} onClick={() => void addRows()} />
        {picked.size > 0 && <ConfirmButton label={busy === "delrows" ? t("Deleting…") : t("Delete {value}", { value: tn(picked.size, "{count} row", "{count} rows") })} question={t("Delete {value1} and their values?", { value1: tn(picked.size, "{count} row", "{count} rows") })} yes={t("Delete")} disabled={!!busy} onConfirm={() => void deleteRows()} />}
        {cols.length > 0 && d.rows.length > 0 && <span className="text-body-2-regular text-text-tertiary">{t("Click a cell to edit it")}</span>}
      </div>
      <DataTable label={d.table.name} rows={d.rows} columns={columns} empty={t("No rows yet")} minWidth={cols.length > 4 ? "min-w-[960px]" : "min-w-[560px]"} />
      {d.rows.length < d.total_rows && <Note>{tn(d.rows.length, "Showing the first {count} row.", "Showing the first {count} rows.")}</Note>} {/* not-a-count: counts the rows this panel shows */}
    </div>
  );
}

/* ================================================================ Import */

export function LiveImport() {
  const { openArtifact } = useFrame();
  const [file, setFile] = useState<{ name: string; header: string[]; lines: string[][] } | null>(null);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false); const [problem, setProblem] = useState("");
  const pick = async (f: File | undefined) => {
    if (!f) return; setProblem("");
    try {
      const rows = await readSpreadsheet(f);
      const w = Math.max(0, ...rows.map((r) => r.length));
      const header = Array.from({ length: w }, (_, i) => String(rows[0]?.[i] ?? "").trim() || t("Column {value1}", { value1: i + 1 }));
      setFile({ name: f.name, header, lines: rows.slice(1).filter((l) => l.some((x) => String(x ?? "").trim())) }); setName(f.name.replace(/\.(csv|xlsx|xls|tsv)$/i, ""));
    } catch { setProblem(t("Couldn't read that file · use a .csv or .xlsx")); }
  };
  const go = async () => {
    if (!file) return; setBusy(true); setProblem("");
    const rows = file.lines.map((l) => Object.fromEntries(file.header.map((h, i) => [h, String(l[i] ?? "")])));
    const r = await send("/api/outbound/import", { name: name.trim() || file.name, rows });
    setBusy(false);
    if (!r.ok) return setProblem(r.error);
    openArtifact(`list:${r.j.table_id}`);
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Import a list")} sub={t("A .csv or .xlsx, up to 5,000 rows · the first row is the column names")} right={file ? <Primary busy={!!busy} label={busy ? t("Importing…") : t("Import {value}", { value: tn(file.lines.length, "{count} row", "{count} rows") })} disabled={busy || !file.lines.length || file.lines.length > 5000} onClick={() => void go()} /> : undefined} />
      <Problem text={problem} />
      {!file ? (
        <label className="flex min-h-32 cursor-pointer flex-col items-center justify-center gap-2 rounded-2xl border border-dashed border-separator-border bg-background-secondary-default px-4 py-6 text-center">
          <RiUploadCloud2Line className="size-6 text-foreground-icon-secondary" aria-hidden />
          <span className="text-body-medium text-text-primary">{t("Pick a file")}</span>
          <input type="file" accept=".csv,.xlsx,.xls,.tsv,text/csv" className="sr-only" onChange={(e) => void pick(e.target.files?.[0])} />
        </label>
      ) : (
        <>
          <Group title={`${tn(file.lines.length, "{count} row", "{count} rows")} · ${tn(file.header.length, "{count} column", "{count} columns")}`}>
            <Row label={t("List name")}><input aria-label={t("List name")} className={`${input} min-w-[14rem] flex-1`} value={name} onChange={(e) => setName(e.target.value)} /></Row>
            <Row label={t("Columns")} sub={file.header.join(" · ")} />
            {file.lines.slice(0, 3).map((l, i) => <Row key={i} label={<span className="text-text-secondary">{l.slice(0, 4).join(" · ")}</span>} />)}
          </Group>
          <div><Primary label={t("Pick another file")} variant="ghost" onClick={() => setFile(null)} /></div>
          {file.lines.length > 5000 && <Note>{t("Up to 5,000 rows per file.")}</Note>}
        </>
      )}
    </div>
  );
}

/* ================================================================ Find (search, then save) */

type Count = { about: number; plus?: boolean; description: string; estimate: Record<string, number>; cap?: number };
const SIZES = ["1-10", "11-50", "51-200", "201-500", "501-1,000", "1,001-5,000", "5,001-10,000", "10,001+"];
const split = (s: string) => s.split(/[,\n]/).map((x) => x.trim()).filter(Boolean);
const CHOICES = [25, 100, 500, 1000, 5000];

export function LiveFind() {
  const { openArtifact } = useFrame();
  const [kind, setKind] = useState<"people" | "companies">("people");
  const [f, setF] = useState({ describe: "", titles: "", locations: "", industries: "", keywords: "" });
  const [sizes, setSizes] = useState<string[]>([]);
  const [c, setC] = useState<Count | null>(null);
  const [n, setN] = useState(25);
  const [name, setName] = useState("");
  const [busy, setBusy] = useState<"count" | "import" | null>(null);
  const [problem, setProblem] = useState("");
  const filters = () => ({ kind, ...(f.describe.trim() ? { describe: f.describe.trim() } : {}), ...(kind === "people" && f.titles.trim() ? { titles: split(f.titles) } : {}),
    ...(f.locations.trim() ? { locations: split(f.locations) } : {}), ...(f.industries.trim() ? { industries: split(f.industries) } : {}), ...(f.keywords.trim() ? { keywords: split(f.keywords) } : {}), ...(sizes.length ? { size_bands: sizes } : {}) });
  const change = (k: keyof typeof f, v: string) => { setF({ ...f, [k]: v }); setC(null); };
  const count = async () => {
    setBusy("count"); setProblem("");
    const r = await send("/api/outbound/search", { action: "count", filters: filters() });
    setBusy(null);
    if (!r.ok) return setProblem(r.error);
    setC(r.j); const max = Math.min(r.j.about, r.j.cap ?? 50000); setN(CHOICES.find((x) => x >= Math.min(25, max)) ?? 25);
    if (!name) setName(r.j.description ? String(r.j.description).slice(0, 60) : kind === "people" ? "People" : "Companies");
  };
  const save = async () => {
    setBusy("import"); setProblem("");
    const r = await send("/api/outbound/search", { action: "import", filters: filters(), limit: n, name: name.trim() || undefined });
    setBusy(null);
    if (!r.ok) return setProblem(r.error);
    if (r.j?.table_id) openArtifact(`list:${r.j.table_id}`);
  };
  const max = c ? Math.min(c.about, c.cap ?? 50000) : 0;
  const opts = c ? [...CHOICES.filter((x) => x < max), ...(max > 0 && !CHOICES.includes(max) && max <= 5000 ? [max] : [])].filter((x) => x <= 5000) : [];
  const price = (k: number) => { const e = c?.estimate?.[String(k)]; if (e !== undefined) return cents(e); const per = (c?.estimate?.["5000"] ?? 0) / 5000; return cents(per * k); };
  const field = (k: keyof typeof f, label: string, ph: string) => <Row label={tx(label)}><input aria-label={tx(label)} className={`${input} min-w-[14rem] flex-1`} placeholder={tx(ph)} value={f[k]} onChange={(e) => change(k, e.target.value)} /></Row>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Find leads")} sub={t("Count first (free), then save to a new list")} right={!c ? <Primary busy={busy === "count"} label={busy === "count" ? t("Counting…") : kind === "people" ? t("Count people") : t("Count companies")} disabled={!!busy} onClick={() => void count()} /> : max > 0 ? <Primary busy={busy === "import"} label={busy === "import" ? t("Saving…") : t("Save {value} to a new list", { value: kind === "people" ? tn(Math.min(n, max), "{count} person", "{count} people") : tn(Math.min(n, max), "{count} company", "{count} companies") })} price={price(Math.min(n, max))} disabled={!!busy} onClick={() => void save()} /> : undefined} />
      <div className="flex px-1"><div role="radiogroup" aria-label={t("Find")} className="flex w-fit gap-1 rounded-full bg-background-tertiary-default p-1">
          {(["people", "companies"] as const).map((k) => <button key={k} type="button" role="radio" aria-checked={kind === k} onClick={() => { setKind(k); setC(null); }} className={`h-8 cursor-pointer rounded-full px-3 text-body-2-medium max-lg:h-10 ${kind === k ? "bg-background-primary-default text-text-primary shadow-xs" : "text-text-secondary"}`}>{k === "people" ? t("People") : t("Companies")}</button>)}
        </div></div>
      <Problem text={problem} />
      <Group>
        {field("describe", "Describe them", kind === "people" ? "Heads of finance at US logistics companies" : "B2B software companies selling to hospitals")}
        {kind === "people" && field("titles", "Job titles", "VP Sales, Head of Growth")}
        {field("locations", "Locations", "United States, Canada")}
        {field("industries", "Industries", "Software, Logistics")}
        {field("keywords", "Keywords", "SaaS, marketplace")}
        <Row label={t("Company size")}>
          <span className="flex flex-wrap gap-1.5">
            {SIZES.map((s) => <button key={s} type="button" aria-pressed={sizes.includes(s)} onClick={() => { setSizes(sizes.includes(s) ? sizes.filter((x) => x !== s) : [...sizes, s]); setC(null); }} className={`min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ${sizes.includes(s) ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`}>{s}</button>)}
          </span>
        </Row>
      </Group>
      {c && (
        <>
          <Group title={<span className="tabular-nums">{t("About {value1}{value2} {kind}", { value1: nf(c.about), value2: c.plus ? "+" : "", kind })}</span>}>
            {c.description && <Row label={<span className="text-text-secondary">{c.description}</span>} />}
            {max > 0 && <Row label={t("List name")}><input aria-label={t("List name")} className={`${input} min-w-[14rem] flex-1`} value={name} onChange={(e) => setName(e.target.value)} /></Row>}
            {max > 0 && (
              <Row label={t("How many")}>
                <span className="flex flex-wrap gap-1.5">
                  {(opts.length ? opts : [max]).map((k) => <button key={k} type="button" aria-pressed={n === k} onClick={() => setN(k)} className={`min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium tabular-nums ${n === k ? "bg-accent-500 text-white" : "bg-background-tertiary-default text-text-secondary"}`}>{nf(k)}</button>)}
                </span>
              </Row>
            )}
          </Group>
          {max > 0 ? (
            <div><Primary label={t("Change filters")} variant="ghost" onClick={() => setC(null)} /></div>
          ) : <EmptyState icon={RiSearchLine} title={t("No matches")} hint={t("Loosen a filter and count again.")} action={<Primary label={t("Change filters")} variant="secondary" onClick={() => setC(null)} />} />}
        </>
      )}
      <div><Primary label={t("Open lists")} variant="ghost" onClick={() => openArtifact("lists")} /></div>
    </div>
  );
}
