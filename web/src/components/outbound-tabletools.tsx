"use client";
// Table tools: Filter, Sort and saved Views in the table's toolbar, and Remove duplicates with a
// preview. Filters and sorting work on the rows the table has loaded.
import { useEffect, useRef, useState } from "react";
import { Modal } from "@/components/shell";
import { Icon } from "@/components/icons";
import { post } from "@/components/outbound-agent";
import { usePublicOrigin } from "@/lib/public-origin";

type Col = { key: string; name: string; kind: string };
export type Op = "contains" | "is" | "not" | "any" | "none" | "empty" | "filled" | "gt" | "lt";
export type ViewSpec = { filters: { col: string; op: Op; value?: string; g?: number }[]; sort: { col: string; dir: "asc" | "desc" } | null; sorts?: { col: string; dir: "asc" | "desc" }[]; hidden: string[] };
export const EMPTY_VIEW: ViewSpec = { filters: [], sort: null, hidden: [] };
const OPS: [Op, string][] = [["any", "is any of"], ["none", "is none of"], ["contains", "contains"], ["is", "is"], ["not", "is not"], ["filled", "has a value"], ["empty", "is empty"], ["gt", "more than"], ["lt", "less than"]];
/** "is any of" / "is none of" keep their picks one per line. */
const picksOf = (v?: string) => String(v ?? "").split("\n").map((x) => x.trim()).filter(Boolean);

type CellLike = { status: string; display: string } | undefined;
const val = (c: CellLike) => (c?.status === "done" ? String(c.display ?? "") : "");
const num = (s: string) => { const m = s.replace(/,/g, "").match(/-?\d+(\.\d+)?/); return m ? Number(m[0]) : NaN; };

/** Does a row pass? Every filter in a group must match; any one group is enough ("or"). */
export function passes(spec: ViewSpec, cells: Record<string, CellLike>) {
  if (!spec.filters.length) return true;
  const groups = [...new Set(spec.filters.map((f) => f.g ?? 0))];
  return groups.some((g) => spec.filters.filter((f) => (f.g ?? 0) === g).every((f) => {
    const v = val(cells[f.col]).toLowerCase(), w = String(f.value ?? "").trim().toLowerCase();
    switch (f.op) {
      case "contains": return !w || v.includes(w);
      case "is": return v === w;
      case "any": case "none": { const ws = picksOf(f.value).map((x) => x.toLowerCase()); if (!ws.length) return true; const hit = ws.includes(v.trim()) || v.split(/,\s*/).some((p) => ws.includes(p.trim())); return f.op === "any" ? hit : !hit; }
      case "not": return v !== w;
      case "filled": return !!v.trim();
      case "empty": return !v.trim();
      case "gt": return num(v) > num(w);
      case "lt": return num(v) < num(w);
    }
  }));
}
/** Sort rows by one or more columns (then by…): numbers as numbers, empty values last; or by date added / last changed. */
type RowMeta = { added?: string; changed?: string };
export function sorter(spec: ViewSpec) {
  const list = [spec.sort, ...(spec.sorts ?? [])].filter(Boolean) as { col: string; dir: "asc" | "desc" }[];
  if (!list.length) return null;
  const one = (s: { col: string; dir: "asc" | "desc" }, a: Record<string, CellLike>, b: Record<string, CellLike>, ma?: RowMeta, mb?: RowMeta) => {
    if (s.col === "__created" || s.col === "__updated") {
      const k = s.col === "__created" ? "added" : "changed";
      const x = Date.parse(ma?.[k] ?? "") || 0, y = Date.parse(mb?.[k] ?? "") || 0;
      return s.dir === "asc" ? x - y : y - x;
    }
    const x = val(a[s.col]), y = val(b[s.col]);
    if (!x && !y) return 0; if (!x) return 1; if (!y) return -1;
    const nx = num(x), ny = num(y);
    const c = !Number.isNaN(nx) && !Number.isNaN(ny) && /^[\s\d.,$%-]+$/.test(x + y) ? nx - ny : x.localeCompare(y, undefined, { sensitivity: "base", numeric: true });
    return s.dir === "asc" ? c : -c;
  };
  return (a: Record<string, CellLike>, b: Record<string, CellLike>, ma?: RowMeta, mb?: RowMeta) => {
    for (const s of list) { const c = one(s, a, b, ma, mb); if (c) return c; }
    return 0;
  };
}
export const DATE_SORTS: [string, string][] = [["__created", "Date added"], ["__updated", "Last changed"]];

type SavedView = { id: string; name: string; spec: ViewSpec };

/** A searchable field picker. */
function FieldPick({ value, options, onChange, label, empty }: { value: string; options: { value: string; label: string; group?: string }[]; onChange: (v: string) => void; label: string; empty?: string }) {
  const [open, setOpen] = useState(false); const [q, setQ] = useState("");
  const cur = options.find((o) => o.value === value);
  const list = options.filter((o) => !q || o.label.toLowerCase().includes(q.toLowerCase()));
  return <span className="tb-fpick">
    <button type="button" className="input ob-select tb-fpickbtn" aria-label={label} onClick={(e) => { e.stopPropagation(); setOpen(!open); setQ(""); }}>{cur?.label ?? empty ?? "Pick a field"}</button>
    {open && <div className="pl-menu tb-fpickmenu" onClick={(e) => e.stopPropagation()}>
      <div className="tb-psearch"><Icon name="search" size={13} /><input autoFocus placeholder="Search fields…" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && list[0]) { onChange(list[0].value); setOpen(false); } if (e.key === "Escape") setOpen(false); }} /></div>
      {empty && <button onClick={() => { onChange(""); setOpen(false); }}>{empty}</button>}
      {list.map((o, i) => <span key={o.value} style={{ display: "contents" }}>{o.group && o.group !== list[i - 1]?.group && <span className="tiny dim tb-menuhead">{o.group}</span>}<button className={o.value === value ? "on" : ""} onClick={() => { onChange(o.value); setOpen(false); }}>{o.label}</button></span>)}
      {!list.length && <span className="small dim" style={{ padding: 8 }}>No field matches</span>}
    </div>}
  </span>;
}
/** The filter's value list: this column's values in the table, with how
 *  many rows hold each; tick several; typing adds a value that isn't listed. */
function ValuePick({ values, picked, onChange }: { values: [string, number][] | null; picked: string[]; onChange: (v: string[]) => void }) {
  const [open, setOpen] = useState(false); const [t, setT] = useState("");
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!open) return; const k = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; addEventListener("mousedown", k); return () => removeEventListener("mousedown", k); }, [open]);
  const has = (o: string) => picked.some((p) => p.toLowerCase() === o.toLowerCase());
  const flip = (o: string) => onChange(has(o) ? picked.filter((p) => p.toLowerCase() !== o.toLowerCase()) : [...picked, o]);
  const all: [string, number | null][] = [...(values ?? []), ...picked.filter((p) => !(values ?? []).some(([v]) => v.toLowerCase() === p.toLowerCase())).map((p) => [p, null] as [string, null])];
  const shown = all.filter(([o]) => o.toLowerCase().includes(t.trim().toLowerCase()));
  const typed = t.trim() && !all.some(([o]) => o.toLowerCase() === t.trim().toLowerCase()) ? t.trim() : null;
  return <span className="tb-vpick" ref={ref}>
    <button type="button" className="input tb-fpickbtn tb-vbtn" aria-label="Values" onClick={() => setOpen(!open)}>{picked.length ? (picked.length === 1 ? picked[0] : `${picked.length} selected`) : "Pick values"}</button>
    {open && <div className="fd-menu tb-vmenu">
      <input autoFocus className="input" placeholder="Search or type…" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); const v = shown[0]?.[0] ?? typed; if (v && !has(v)) flip(v); setT(""); } else if (e.key === "Escape") setOpen(false); }} />
      <div className="fd-opts" role="listbox" aria-multiselectable>
        {values === null && <span className="tiny dim" style={{ padding: 8 }}>Loading…</span>}
        {shown.map(([o, n]) => <label key={o} className="fd-opt"><input type="checkbox" checked={has(o)} onChange={() => flip(o)} /><span className="grow">{o}</span>{n != null && <span className="tiny dim">{n}</span>}</label>)}
        {typed && <button type="button" className="fd-opt" onClick={() => { flip(typed); setT(""); }}><Icon name="plus" size={13} />Add “{typed}”</button>}
        {values !== null && !shown.length && !typed && <span className="tiny dim" style={{ padding: 8 }}>No match</span>}
      </div>
    </div>}
  </span>;
}
/** Picked values under a rule: the first few as chips, then "+N more" with the full list (search, remove, Remove all). */
function PickedChips({ picked, onChange, none }: { picked: string[]; onChange: (v: string[]) => void; none?: boolean }) {
  const [all, setAll] = useState(false); const [t, setT] = useState("");
  if (!picked.length) return null;
  const SHOW = 3; const rest = picked.length - SHOW;
  const chip = (v: string) => <span key={v} className={`lf-chip ${none ? "exc" : ""}`}>{none ? `Not ${v}` : v}<button type="button" aria-label={`Remove ${v}`} onClick={() => onChange(picked.filter((x) => x !== v))}>×</button></span>;
  return <div className="tb-picked">
    {picked.slice(0, SHOW).map(chip)}
    {rest > 0 && <span className="tb-more"><button type="button" className="linkbtn small" onClick={() => setAll(!all)}>+{rest} more</button>
      {all && <div className="fd-menu tb-vmenu tb-allpicks" onClick={(e) => e.stopPropagation()}>
        <div className="spread"><b className="small">{picked.length} picked</b><button type="button" className="linkbtn small" onClick={() => { onChange([]); setAll(false); }}>Remove all</button></div>
        <input autoFocus className="input" placeholder="Search…" value={t} onChange={(e) => setT(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setAll(false); }} />
        <div className="fd-opts">{picked.filter((v) => v.toLowerCase().includes(t.trim().toLowerCase())).map((v) => <span key={v} className="fd-opt"><span className="grow">{v}</span><button type="button" className="ob-mv" aria-label={`Remove ${v}`} onClick={() => onChange(picked.filter((x) => x !== v))}>✕</button></span>)}</div>
      </div>}</span>}
  </div>;
}
const move = <T,>(a: T[], from: number, to: number) => { const b = [...a]; const [x] = b.splice(from, 1); b.splice(to, 0, x!); return b; };

export function ViewBar({ tableId, cols, spec, onChange, icons, openFilter, presets }: { tableId: string; cols: Col[]; spec: ViewSpec; onChange: (s: ViewSpec) => void; icons?: boolean; openFilter?: number; presets?: { id: string; label: string; count: number; on: boolean; pick: () => void }[] }) {
  const [dragF, setDragF] = useState<number | null>(null); const [dragS, setDragS] = useState<number | null>(null);
  const [open, setOpen] = useState<null | "filter" | "sort" | "views">(null);
  // "Filter on this column" (a column's menu) opens the filter with that column ready to type into.
  useEffect(() => { if (openFilter) setTimeout(() => { setOpen("filter"); setTimeout(() => { const ins = document.querySelectorAll<HTMLInputElement>(".ob-pop .ob-frow input"); ins[ins.length - 1]?.focus(); }, 50); }, 0); }, [openFilter]);
  const [views, setViews] = useState<SavedView[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch(`/api/outbound/tableops?table_id=${tableId}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setViews(j.views ?? [])).catch(() => {}); }, [tableId]);
  useEffect(() => { if (!open) return; const close = () => setOpen(null); addEventListener("click", close); return () => removeEventListener("click", close); }, [open]);
  const colName = (k: string) => cols.find((c) => c.key === k)?.name ?? DATE_SORTS.find(([d]) => d === k)?.[1] ?? k;
  const setF = (i: number, patch: Partial<ViewSpec["filters"][number]>) => onChange({ ...spec, filters: spec.filters.map((f, k) => (k === i ? { ...f, ...patch } : f)) });
  async function save(asNew: boolean) {
    const n = asNew ? name.trim() : views.find((v) => v.id === active)?.name ?? name.trim();
    const { ok, j } = await post("/api/outbound/tableops", { action: "view", table_id: tableId, name: n, spec, ...(asNew || !active ? {} : { id: active }) });
    if (!ok) return setErr(j.error);
    setErr(null); setName("");
    setViews((vs) => (vs.some((v) => v.id === j.id) ? vs.map((v) => (v.id === j.id ? j : v)) : [...vs, j])); setActive(j.id);
  }
  async function remove(id: string) {
    await post("/api/outbound/tableops", { action: "delete_view", table_id: tableId, id });
    setViews((vs) => vs.filter((v) => v.id !== id)); if (active === id) setActive(null);
  }
  const stop = (e: React.MouseEvent) => e.stopPropagation();
  // Each column's values in this table, fetched once when a filter uses it; a short list gets "is any of" by default.
  const [vals, setVals] = useState<Record<string, { values: [string, number][]; filled: number; distinct: number }>>({});
  const want = open === "filter" ? [...new Set(spec.filters.map((f) => f.col))].filter((k) => k && !vals[k]) : [];
  useEffect(() => { for (const k of want) fetch(`/api/outbound/tableops?table_id=${tableId}&col_values=${encodeURIComponent(k)}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setVals((v) => ({ ...v, [k]: { values: j.values ?? [], filled: j.filled ?? 0, distinct: j.distinct ?? 0 } }))).catch(() => {}); }, [want.join("|")]); // eslint-disable-line react-hooks/exhaustive-deps
  const listy = (k: string) => { const x = vals[k]; return !!x && x.distinct > 0 && (x.distinct <= 40 || x.distinct / Math.max(1, x.filled) <= 0.5); };
  // A blank "contains" rule on a short-list column turns into "is any of" once its values arrive.
  useEffect(() => { if (spec.filters.some((f) => f.op === "contains" && !String(f.value ?? "").trim() && listy(f.col))) onChange({ ...spec, filters: spec.filters.map((f) => (f.op === "contains" && !String(f.value ?? "").trim() && listy(f.col) ? { ...f, op: "any" } : f)) }); }, [vals]); // eslint-disable-line react-hooks/exhaustive-deps
  // A filter only counts once it has a value (or is "is empty" / "is filled"); a blank rule filters nothing.
  const live = spec.filters.filter((f) => ["filled", "empty"].includes(f.op) || String(f.value ?? "").trim()).length;
  const activeName = views.find((v) => v.id === active)?.name;
  return (
    <span className="ob-viewbar" onClick={stop}>
      <span className="pl-more">
        {icons ? <button className={`tb-btn icon ${live ? "on" : ""}`} aria-label="Filter" title="Filter" onClick={() => setOpen(open === "filter" ? null : "filter")}><Icon name="filter" size={14} />{live ? <b className="tb-badge">{live}</b> : null}</button>
          : <button className={`btn small ${live ? "" : "ghost"}`} onClick={() => setOpen(open === "filter" ? null : "filter")}>Filter{live ? ` · ${live}` : ""}</button>}
        {open === "filter" && <div className="pl-menu ob-pop tb-fpop" onClick={stop}>
          <b className="small">Filters</b>
          {!spec.filters.length && <div className="tb-fempty"><span className="small">No filters applied</span><span className="tiny dim">Add filters to refine your rows.</span></div>}
          {spec.filters.map((f, i) => (
            <div key={i} className={`col tb-rule ${dragF === i ? "drag" : ""}`} style={{ gap: 4 }} draggable onDragStart={() => setDragF(i)} onDragEnd={() => setDragF(null)} onDragOver={(e) => dragF !== null && e.preventDefault()} onDrop={() => { if (dragF !== null && dragF !== i) onChange({ ...spec, filters: move(spec.filters, dragF, i) }); setDragF(null); }}>
            {i > 0 && (spec.filters[i - 1].g ?? 0) !== (f.g ?? 0) && <span className="tb-or">or</span>}
            <div className="ob-frow tb-frow">
              <span className="tb-grip" title="Drag to reorder" aria-hidden>⋮⋮</span>
              <span className="tiny dim tb-where">{i === 0 ? "Where" : (spec.filters[i - 1].g ?? 0) !== (f.g ?? 0) ? "Or" : "And"}</span>
              <FieldPick label="Column" value={f.col} options={cols.map((c) => ({ value: c.key, label: c.name }))} onChange={(v) => setF(i, { col: v, value: "", op: "contains" })} />
              <select className="input ob-select" aria-label="Condition" value={f.op} onChange={(e) => { const op = e.target.value as Op; const toList = op === "any" || op === "none", fromList = f.op === "any" || f.op === "none"; setF(i, { op, ...(toList !== fromList ? { value: "" } : {}) }); }}>{OPS.filter(([o]) => (o !== "any" && o !== "none") || listy(f.col) || f.op === o).map(([o, l]) => <option key={o} value={o}>{l}</option>)}</select>
              {f.op === "any" || f.op === "none" ? <ValuePick values={vals[f.col]?.values ?? null} picked={picksOf(f.value)} onChange={(v) => setF(i, { value: v.join("\n") })} />
                : !["filled", "empty"].includes(f.op) ? <input className="input" aria-label="Value" placeholder={f.op === "gt" || f.op === "lt" ? "Number" : "Value"} value={f.value ?? ""} onChange={(e) => setF(i, { value: e.target.value })} /> : <span />}
              <button className="ob-mv" aria-label="Remove filter" onClick={() => onChange({ ...spec, filters: spec.filters.filter((_, k) => k !== i) })}>✕</button>
            </div>
            {(f.op === "any" || f.op === "none") && <PickedChips picked={picksOf(f.value)} none={f.op === "none"} onChange={(v) => setF(i, { value: v.join("\n") })} />}
            </div>))}
          <div className="row" style={{ gap: 8 }}>
            <button className="linkbtn small" onClick={() => onChange({ ...spec, filters: [...spec.filters, { col: cols[0]?.key ?? "", op: "contains", value: "", g: spec.filters.length ? spec.filters[spec.filters.length - 1].g ?? 0 : 0 }] })}>+ Add filter</button>
            {spec.filters.length > 0 && <button className="linkbtn small" title="Rows that match this group, or the one above" onClick={() => onChange({ ...spec, filters: [...spec.filters, { col: cols[0]?.key ?? "", op: "contains", value: "", g: Math.max(...spec.filters.map((f) => f.g ?? 0)) + 1 }] })}>+ Add an “or” group</button>}
            {spec.filters.length > 0 && <button className="linkbtn small" onClick={() => onChange({ ...spec, filters: [] })}>Clear</button>}
          </div>
          <span className="tiny dim">{new Set(spec.filters.map((f) => f.g ?? 0)).size > 1 ? "Rows matching every filter in any one group." : "Rows matching every filter."}</span>
        </div>}
      </span>
      <span className="pl-more">
        {icons ? <button className={`tb-btn icon ${spec.sort ? "on" : ""}`} aria-label="Sort" title={spec.sort ? `Sorted by ${colName(spec.sort.col)}${spec.sorts?.length ? ` +${spec.sorts.length}` : ""} ${spec.sort.dir === "asc" ? "A→Z" : "Z→A"}` : "Sort"} onClick={() => setOpen(open === "sort" ? null : "sort")}><Icon name="updown" size={14} />{spec.sort ? <b className="tb-badge">{1 + (spec.sorts?.length ?? 0)}</b> : null}</button>
          : <button className={`btn small ${spec.sort ? "" : "ghost"}`} onClick={() => setOpen(open === "sort" ? null : "sort")}>{spec.sort ? `Sort · ${colName(spec.sort.col)} ${spec.sort.dir === "asc" ? "↑" : "↓"}` : "Sort"}</button>}
        {open === "sort" && <div className="pl-menu ob-pop" onClick={stop}>
          {[spec.sort, ...(spec.sorts ?? [])].map((so, i) => {
            const set = (v: { col: string; dir: "asc" | "desc" } | null) => {
              if (i === 0) { const rest = spec.sorts ?? []; return onChange(v ? { ...spec, sort: v } : { ...spec, sort: rest[0] ?? null, sorts: rest.slice(1) }); }
              const rest = [...(spec.sorts ?? [])]; if (v) rest[i - 1] = v; else rest.splice(i - 1, 1); onChange({ ...spec, sorts: rest });
            };
            const date = so && so.col.startsWith("__");
            const all = [spec.sort, ...(spec.sorts ?? [])].filter(Boolean) as { col: string; dir: "asc" | "desc" }[];
            return <div key={i} className={`ob-frow tb-frow ${dragS === i ? "drag" : ""}`} style={{ gridTemplateColumns: "auto auto 1fr auto" }} draggable={!!so} onDragStart={() => setDragS(i)} onDragEnd={() => setDragS(null)} onDragOver={(e) => dragS !== null && e.preventDefault()} onDrop={() => { if (dragS !== null && dragS !== i && so) { const m = move(all, dragS, i); onChange({ ...spec, sort: m[0] ?? null, sorts: m.slice(1) }); } setDragS(null); }}>
              <span className="tb-grip" title="Drag to reorder" aria-hidden>⋮⋮</span>
              <span className="tiny dim" style={{ minWidth: 34 }}>{i === 0 ? "Sort by" : "then"}</span>
              <FieldPick label={i === 0 ? "Sort by" : "Then by"} value={so?.col ?? ""} empty={i === 0 ? "No sort" : "Remove"} options={[...cols.map((c) => ({ value: c.key, label: c.name, group: "Columns" })), ...DATE_SORTS.map(([k, l]) => ({ value: k, label: l, group: "Rows" }))]} onChange={(v) => set(v ? { col: v, dir: so?.dir ?? (v.startsWith("__") ? "desc" : "asc") } : null)} />
              <div className="chips"><button className={so?.dir !== "desc" ? "on" : ""} disabled={!so} onClick={() => so && set({ ...so, dir: "asc" })}>{date ? "Oldest" : "A→Z"}</button><button className={so?.dir === "desc" ? "on" : ""} disabled={!so} onClick={() => so && set({ ...so, dir: "desc" })}>{date ? "Newest" : "Z→A"}</button></div>
            </div>;
          })}
          <div className="row" style={{ gap: 10 }}>{spec.sort && <button className="linkbtn small" onClick={() => onChange({ ...spec, sorts: [...(spec.sorts ?? []), { col: cols.find((c) => ![spec.sort?.col, ...(spec.sorts ?? []).map((x) => x.col)].includes(c.key))?.key ?? "__created", dir: "asc" }] })}>+ Add sort</button>}{spec.sort && <button className="linkbtn small" onClick={() => onChange({ ...spec, sort: null, sorts: [] })}>Reset sorting</button>}</div>
        </div>}
      </span>
      <span className="pl-more">
        {icons ? <button className="tb-btn" title="Filters, sorting and hidden columns are saved per view" onClick={() => setOpen(open === "views" ? null : "views")}><Icon name="table" size={14} />{activeName ?? "Main"}<Icon name="down" size={13} /></button>
          : <button className="btn small ghost" onClick={() => setOpen(open === "views" ? null : "views")}>{activeName ? `View · ${activeName}` : "Views"}{spec.hidden.length ? ` · ${spec.hidden.length} hidden` : ""}</button>}
        {open === "views" && <div className="pl-menu ob-pop" onClick={stop}>
          <button className={!active && !presets?.some((p) => p.on) ? "on" : ""} onClick={() => { setActive(null); onChange({ ...EMPTY_VIEW }); presets?.find((p) => p.id === "all")?.pick(); setOpen(null); }}>Main</button>
          {presets && presets.filter((p) => p.id !== "all").length > 0 && <><span className="tiny dim tb-menuhead">Presets</span>{presets.filter((p) => p.id !== "all").map((p) => <button key={p.id} className={p.on ? "on" : ""} onClick={() => { p.pick(); setOpen(null); }}>{p.label}<span className="grow" /><span className="dim">{p.count}</span></button>)}</>}
          {views.length > 0 && <span className="tiny dim tb-menuhead">Saved views</span>}
          {views.map((v) => <div key={v.id} className="ob-vrow"><button className={active === v.id ? "on" : ""} onClick={() => { setActive(v.id); onChange({ ...EMPTY_VIEW, ...v.spec }); setOpen(null); }}>{v.name}</button><button className="ob-mv" aria-label={`Delete ${v.name}`} onClick={() => remove(v.id)}>✕</button></div>)}
          {spec.hidden.length > 0 && <button onClick={() => onChange({ ...spec, hidden: [] })}>Show {spec.hidden.length} hidden {spec.hidden.length === 1 ? "column" : "columns"}</button>}
          <div className="ob-frow" style={{ gridTemplateColumns: "1fr auto" }}><input className="input" placeholder="Name this view" value={name} onChange={(e) => setName(e.target.value)} /><button className="btn small" disabled={!name.trim()} onClick={() => save(true)}>Save view</button></div>
          {active && <button onClick={() => save(false)}>Update “{activeName}” with what&apos;s shown</button>}
          {err && <span className="small" style={{ color: "var(--bad)" }}>{err}</span>}
          <span className="tiny dim">A view keeps the filters, sort and hidden columns.</span>
        </div>}
      </span>
    </span>
  );
}

export function DedupeModal({ tableId, cols, onClose, onDone }: { tableId: string; cols: Col[]; onClose: () => void; onDone: (n: number) => void }) {
  const guess = cols.filter((c) => /^(domain|email|work_email|linkedin|linkedin_url)$/.test(c.key)).map((c) => c.key).slice(0, 1);
  const [keys, setKeys] = useState<string[]>(guess.length ? guess : cols[0] ? [cols[0].key] : []);
  const [keep, setKeep] = useState<"first" | "complete">("complete");
  const [prev, setPrev] = useState<{ duplicates: number; groups: number } | null>(null);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { setPrev(null); if (!keys.length) return; post("/api/outbound/tableops", { action: "dedupe", table_id: tableId, keys, keep, dry: true }).then(({ ok, j }) => (ok ? setPrev(j) : setErr(j.error))); }, [keys.join(","), keep]); // eslint-disable-line react-hooks/exhaustive-deps
  async function go() {
    setBusy(true);
    const { ok, j } = await post("/api/outbound/tableops", { action: "dedupe", table_id: tableId, keys, keep });
    setBusy(false);
    if (!ok) return setErr(j.error);
    onDone(j.removed);
  }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Remove duplicates</h2>
      <div className="small dim">Two rows are the same when these columns match (case and spaces ignored; empty values never match).</div>
      <div className="ob-dedupe">{cols.map((c) => <label key={c.key} className="row small" style={{ gap: 6 }}><input type="checkbox" checked={keys.includes(c.key)} onChange={() => setKeys(keys.includes(c.key) ? keys.filter((k) => k !== c.key) : [...keys, c.key])} />{c.name}</label>)}</div>
      <label className="spread small"><span className="dim">Keep</span><div className="chips"><button className={keep === "complete" ? "on" : ""} onClick={() => setKeep("complete")}>The most complete row</button><button className={keep === "first" ? "on" : ""} onClick={() => setKeep("first")}>The first row</button></div></label>
      <div className="pl-report small">{!keys.length ? "Pick at least one column." : !prev ? "Counting…" : prev.duplicates ? `${prev.duplicates} duplicate ${prev.duplicates === 1 ? "row" : "rows"} in ${prev.groups} ${prev.groups === 1 ? "group" : "groups"}.` : "No duplicates on these columns."}</div>
      {err && <div className="small" style={{ color: "var(--bad)" }}>{err}</div>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn danger" disabled={busy || !prev?.duplicates} onClick={go}>{prev?.duplicates ? `Remove ${prev.duplicates} ${prev.duplicates === 1 ? "row" : "rows"}` : "Remove"}</button></div>
    </Modal>
  );
}

/** Comments on a row: anyone with access can write; @name mentions someone; resolve when done. */
export function RowComments({ tableId, rowId, colKey, onChange }: { tableId: string; rowId: string; colKey?: string; onChange?: () => void }) {
  const [list, setList] = useState<{ id: string; column_key: string | null; author: string; body: string; notified?: string[]; created_at: string; resolved_at: string | null }[]>([]);
  const [text, setText] = useState(""); const [err, setErr] = useState<string | null>(null);
  const load = () => fetch(`/api/outbound/tableops?table_id=${tableId}&comments=${rowId}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setList(j.comments ?? [])).catch(() => {});
  useEffect(() => { load(); }, [tableId, rowId]); // eslint-disable-line react-hooks/exhaustive-deps
  async function send() {
    const { ok, j } = await post("/api/outbound/tableops", { action: "comment", table_id: tableId, row_id: rowId, column_key: colKey ?? null, body: text });
    if (!ok) return setErr(j.error);
    setText(""); setErr(null); load(); onChange?.();
  }
  async function resolve(id: string) { await post("/api/outbound/tableops", { action: "resolve", table_id: tableId, id }); load(); onChange?.(); }
  const open = list.filter((c) => !c.resolved_at);
  return (
    <div className="col" style={{ gap: 6 }}>
      <b className="small">Comments{open.length ? ` · ${open.length}` : ""}</b>
      {open.map((c) => (
        <div key={c.id} className="ob-comment">
          <div className="spread"><span className="tiny"><b>{c.author}</b> <span className="dim">· {new Date(c.created_at).toLocaleDateString("en-US", { day: "numeric", month: "short" })}{c.column_key ? ` · on ${c.column_key.replace(/_/g, " ")}` : ""}</span></span><button className="linkbtn tiny" onClick={() => resolve(c.id)}>Resolve</button></div>
          <span className="small">{c.body.split(/(@[\w.+-]+(?:@[\w-]+\.[\w.-]+)?)/g).map((part, i) => (part.startsWith("@") ? <b key={i} style={{ color: "var(--acc)" }}>{part}</b> : part))}</span>
          {c.notified?.length ? <span className="tiny dim">Told: {c.notified.join(", ")}</span> : null}
        </div>))}
      <div className="ob-keyrow"><input className="input" placeholder="Comment, @name to mention" value={text} onChange={(e) => setText(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && text.trim()) send(); }} /><button className="btn small" disabled={!text.trim()} onClick={send}>Comment</button></div>
      {err && <span className="small" style={{ color: "var(--bad)" }}>{err}</span>}
    </div>
  );
}

/** Share a read-only link, or save the table's columns as a template. */
export function ShareModal({ tableId, onClose }: { tableId: string; onClose: () => void }) {
  const [token, setToken] = useState<string | null | undefined>(undefined); const [copied, setCopied] = useState(false);
  const pub = usePublicOrigin();
  useEffect(() => { fetch(`/api/outbound/tableops?table_id=${tableId}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setToken(j.share?.token ?? null)); }, [tableId]);
  async function set(on: boolean) { const { j } = await post("/api/outbound/tableops", { action: "share", table_id: tableId, on }); setToken(j.token ?? null); }
  const url = token ? `${pub}/share/t/${token}` : "";
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Share a read-only link</h2>
      <div className="small dim">Anyone with the link sees the table&apos;s values (up to 1,000 rows), nothing else, and can&apos;t change anything. Your team already sees every table.</div>
      {token === undefined ? <div className="small dim">Loading…</div> : token ? (
        <>
          <div className="ob-keyrow"><code className="small" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{url}</code><button className="btn small" onClick={async () => { try { await navigator.clipboard.writeText(url); setCopied(true); } catch { /* select it */ } }}>{copied ? "Copied" : "Copy"}</button></div>
          <div className="row" style={{ justifyContent: "space-between" }}><button className="btn danger small" onClick={() => set(false)}>Stop sharing</button><button className="btn" onClick={onClose}>Done</button></div>
        </>
      ) : <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" onClick={() => set(true)}>Make a link</button></div>}
    </Modal>
  );
}

export function TemplateModal({ tableId, name, onClose }: { tableId: string; name: string; onClose: () => void }) {
  const [n, setN] = useState(name); const [done, setDone] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function save() { const { ok, j } = await post("/api/outbound/tableops", { action: "template", table_id: tableId, name: n }); if (!ok) return setErr(j.error); setDone(true); }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Save as template</h2>
      {done ? <><div className="small">Saved. Start a new table from it under Outbound › Tables › Templates.</div><div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Done</button></div></> : <>
        <div className="small dim">Keeps the columns and their settings (enrichments, waterfalls, formulas, actions), not the rows.</div>
        <input className="input" aria-label="Template name" value={n} onChange={(e) => setN(e.target.value)} />
        {err && <span className="small" style={{ color: "var(--bad)" }}>{err}</span>}
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={!n.trim()} onClick={save}>Save template</button></div>
      </>}
    </Modal>
  );
}
