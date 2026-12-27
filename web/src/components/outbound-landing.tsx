"use client";
import { ICP_HREF } from "@/lib/company-links";
import { whenVisible } from "@/lib/poll";
// Outbound's landing: tables you build with the Assistant, accounts that fit the ICP, or contacts for a list you bring;
// a slim "Waiting for you" bar above. Every fit has a "why" on hover; Keep/Skip has Undo.
import Link from "next/link";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { post } from "./outbound-agent";
import { FindContacts } from "./outbound-find";
import { PipelineTable } from "./outbound-table";
import { AgentPanel } from "./outbound-agent";
import { OutboundHome, useSummary } from "./outbound-pages";
import { CheckChips, Empty, ErrorLine, PageHeader, Section, SkelTable } from "./ui";
import { Icon } from "./icons";
import { ROW_SOURCES } from "./table-addrows";
import { Modal } from "./shell";

type Acc = { id: string; company: string | null; domain: string | null; employees: number | null; country: string | null; fit: { verdict: "keep" | "drop" | "unsure" | null; score: number | null; why: string | null } | null; about: string | null; person: { name: string; title: string | null; linkedin: string | null } | null; email: string | null; email_status: string | null; busy: boolean; decision: "keep" | "skip" | null };
type Criteria = { industries?: string[]; employees_min?: number; employees_max?: number; countries?: string[]; titles?: string[]; signals?: string[]; exclude?: string[]; limit?: number };
type View = { note?: string | null; ask: string; criteria: Criteria; table_id: string | null; play_id?: string; thread_id?: string | null; at?: string; running: boolean; total: number; checked: number; fit: number; rows: Acc[]; past: { id: string; created_at: string; n: number; kept: number }[] };
const day = (d: string) => new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" });
// Outbound lands on the AI table builder; the other ways in are secondary tabs.
const TABS = [["build", "Build with AI"], ["accounts", "Accounts that fit"], ["list", "From a list"], ["tables", "Tables"]] as const;
type Tab = (typeof TABS)[number][0];

export function OutboundFind() {
  const params = useSearchParams(); useRouter();
  const { s } = useSummary(5_000);
  const tab = (params.get("tab") as Tab) || "build";
  if (!s) return <SkelTable rows={6} />;
  if (s.offline) return <OutboundHome plays={null} />;
  // One way in: Find people, Find companies, or bring a list; or describe it; your tables underneath.
  if (tab !== "accounts") return <FindStart s={s} list={tab === "list"} />;
  return (
    <div className="ob-findpage">
      <PageHeader title="Accounts that fit" sub="Your ICP" back={["/outbound", "Home"]} />
      {tab === "accounts" ? <Accounts /> : tab === "list" ? <FindContacts embedded /> : <Tables />}
    </div>
  );
}

function Accounts() {
  const [v, setV] = useState<View | null>(null);
  const [ask] = useState<string | null>(null);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const [undo, setUndo] = useState<{ rows: string[]; text: string } | null>(null);
  const router = useRouter();
  const [side, setSide] = useState(false); const [cell, setCell] = useState<ReactNode | null>(null);
  const [prefill, setPrefill] = useState<{ text: string; n: number } | null>(null);
  const [form, setForm] = useState(false);  // the criteria step: nothing runs until it's filled and confirmed
  const load = useCallback(async () => {
    const r = await fetch(`/api/outbound/find-accounts`, { cache: "no-store" });
    const j = await r.json().catch(() => null); if (j) setV(j);
    return j as View | null;
  }, []);
  useEffect(() => { load(); }, [load]);
  useEffect(() => { if (!v?.running) return; let cancel = () => {}; const t = setTimeout(() => { cancel = whenVisible(() => void load()); }, 1500); return () => { clearTimeout(t); cancel(); }; }, [v, load]);

  const price = useCallback(async (criteria: Criteria) => { const { ok, j } = await post("/api/outbound/find-accounts", { action: "price", ask: ask ?? v?.ask ?? "", criteria }); return ok && typeof j?.up === "number" ? j.up as number : null; }, [ask, v?.ask]);
  async function start(criteria: Criteria, agreed: number) {
    setBusy(true); setErr(null);
    // A long list takes minutes to gather: show it as it goes.
    const show = (criteria.limit ?? 0) > 100 ? setTimeout(() => { setForm(false); void load(); }, 2500) : undefined;
    const { ok, j } = await post("/api/outbound/find-accounts", { ask: ask ?? v?.ask ?? "", criteria, agreed });
    clearTimeout(show); setBusy(false);
    if (!ok) return setErr(j.error);
    setForm(false); load();
  }
  async function decide(rows: string[], decision: "keep" | "skip" | null, text?: string) {
    setUndo(null);
    if (!v?.table_id || !rows.length) return;
    setV({ ...v, rows: v.rows.map((r) => (rows.includes(r.id) ? { ...r, decision } : r)) });  // optimistic
    const { ok, j } = await post("/api/outbound/find-accounts", { action: "decide", table_id: v.table_id, rows, decision });
    if (!ok) { setErr(j.error); load(); return; }
    setUndo(decision && text ? { rows, text } : null);
  }

  if (!v) return <SkelTable rows={8} />;
  const rows = v.rows;
  const decisions = Object.fromEntries(rows.map((r) => [r.id, r.decision]));
  const name = (id: string) => { const r = rows.find((x) => x.id === id); return r?.company ?? r?.domain ?? "1 company"; };
  const pending = rows.filter((r) => r.fit?.verdict === "keep" && !r.decision && !r.busy);
  const counts = { keep: rows.filter((r) => r.fit?.verdict === "keep").length, unsure: rows.filter((r) => r.fit?.verdict === "unsure").length, drop: rows.filter((r) => r.fit?.verdict === "drop").length, kept: rows.filter((r) => r.decision === "keep").length };
  return (
    <>
      {form || !v.table_id ? <CriteriaForm initial={v.criteria} busy={busy} price={price} onRun={start} onCancel={v.table_id ? () => setForm(false) : undefined} /> : (
        <div className="card ob-ask">
          <Icon name="search" size={16} />
          <span className="grow small" title="What this search looked for">{v.ask}</span>
          <button className="btn" disabled={busy || v.running} onClick={() => setForm(true)}>{v.running ? "Finding…" : "New search"}</button>
        </div>
      )}
      {err && <ErrorLine>{err}</ErrorLine>}

      {!v.table_id ? null : (
        <Section
          title={v.running
            ? <span className="row" style={{ gap: 8 }}><span className="spin" />Found {counts.keep} of {v.checked} checked <span className="dim" style={{ fontWeight: 400 }}>· {v.total} in the search</span></span>
            : <>{counts.keep} fit <span className="dim" style={{ fontWeight: 400 }}>of {v.total} checked{v.note ? ` · ${v.note}` : ""}{v.at ? ` · ${day(v.at)}` : ""}</span></>}
          action={pending.length > 0 && <button className="btn primary" onClick={() => decide(pending.map((r) => r.id), "keep", `Saved ${pending.length} to Accounts and People`)} title="Saves each company and its person to Accounts and People">Keep {pending.length} that fit</button>}>
          {undo && <div className="ob-msg"><Icon name="check" size={14} />{undo.text}<button className="linkbtn" onClick={() => { decide(undo.rows, null); setUndo(null); }}>Undo</button></div>}
          <div className={`card ob-findgrid ${side ? "with-side" : ""}`}>
            <PipelineTable key={v.table_id} tableId={v.table_id} find={{ decisions, onDecide: (ids, d) => decide(ids, d, d === "keep" ? `Saved ${ids.length === 1 ? name(ids[0]) : `${ids.length} companies`} to Accounts and People` : d === "skip" ? `Skipped ${ids.length}` : undefined), onPlay: (ids) => { decide(ids, "keep"); router.push("/outbound/plays?new=1"); } }}
              embed={{ onAsk: (text) => { setCell(null); setPrefill({ text, n: Date.now() }); setSide(true); }, onSide: (n) => { setCell(n); if (n) setSide(true); } }} />
            {side && (
              <aside className="pl-side" aria-label="Assistant">
                {cell ?? (v.thread_id ? <AgentPanel threadId={v.thread_id} tableId={v.table_id} prefill={prefill} placeholder="Ask for a new column or a change" onClose={() => setSide(false)} onChanged={() => load()} /> : null)}
              </aside>
            )}
          </div>
          {!v.running && counts.kept > 0 && <div className="row small" style={{ marginTop: 12, gap: 12 }}><Link href="/outbound/accounts">Open Accounts</Link><Link href="/outbound/plays?new=1">Reach them with a play</Link></div>}
        </Section>
      )}

      {v.past.slice(1).filter((p, i) => p.kept > 0 || i < 3).length > 0 && <Section title="Earlier searches" action={<span className="tiny dim" title="Searches with nothing kept hide after 3">Last 3, plus any you kept from</span>}>
        <div className="tcard"><table className="dt ah"><thead><tr><th>Search</th><th className="num">Companies</th><th className="num">Kept</th><th /></tr></thead>
          <tbody>{v.past.slice(1).filter((p, i) => p.kept > 0 || i < 3).map((p) => <tr key={p.id}><td className="small">{new Date(p.created_at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}</td><td className="num">{p.n}</td><td className="num">{p.kept}</td><td style={{ textAlign: "right" }}><Link className="small" href={`/outbound/t/${p.id}`}>Open table</Link></td></tr>)}</tbody>
        </table></div>
      </Section>}
    </>
  );
}

/** Every file: tables, workbooks, agents and recipes in one list. Tabs All Files / Active /
 *  Recents / Favorites, a type filter, sortable columns, and checkboxes for moving several to the trash or favorites. */
type FileRow = { id: string; kind: "table" | "workbook" | "agent" | "recipe"; name: string; href: string; contents: string; created: string | null; modified: string | null; favorite: boolean; active: boolean; opened: string | null; workbook?: string | null; raw?: any };
const KIND_LABEL: Record<FileRow["kind"], string> = { table: "Table", workbook: "Folder", agent: "Agent", recipe: "Recipe" };
const KIND_ICON: Record<FileRow["kind"], string> = { table: "table", workbook: "folder", agent: "sparkles", recipe: "layers" };
const ago = (d: string | null) => {
  if (!d) return "";
  const s = (Date.now() - new Date(d).getTime()) / 1000;
  if (s < 60) return "just now"; if (s < 3600) return `${Math.round(s / 60)} min ago`; if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  return s < 86400 * 7 ? `${Math.round(s / 86400)} d ago` : day(d);
};
/** Every table (the Tables page), or on Overview the last few changed with a link to all (max). */
export function Tables({ max }: { max?: number } = {}) {
  const router = useRouter();
  const [d, setD] = useState<{ own: any[]; runs: any[]; workbooks?: { name: string; tables: number; rows: number; last_run: string | null; schedules: number }[] } | null>(null);
  const [saved, setSaved] = useState<any[]>([]);
  const [wb, setWb] = useState<string | null>(null); const [moving, setMoving] = useState<{ id: string; name: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => {
    fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => setD({ own: [], runs: [] }));
    fetch("/api/outbound/saved", { cache: "no-store" }).then((r) => r.json()).then((j) => setSaved((j.items ?? []).filter((i: any) => !i.deleted_at))).catch(() => {});
  }, []);
  useEffect(() => { load(); }, [load]);
  const [tab, setTab] = useState<"all" | "active" | "recent" | "fav">("all");
  const [type, setType] = useState<"all" | FileRow["kind"]>("all");
  const [sort, setSort] = useState<{ by: "name" | "contents" | "created" | "modified"; desc: boolean }>({ by: "modified", desc: true });
  const [find, setFind] = useState(""); const [menu, setMenu] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [renaming, setRenaming] = useState<{ id: string; name: string } | null>(null);
  useEffect(() => { if (!menu) return; const c = () => setMenu(null); addEventListener("click", c); return () => removeEventListener("click", c); }, [menu]);
  async function manage(id: string, action: string, extra: Record<string, any> = {}, quiet = false) { const { ok, j } = await post("/api/outbound/tables/manage", { id, action, ...extra }); if (!ok) alert(j.error); if (!quiet) load(); }
  const [tpl, setTpl] = useState<{ id: string; name: string; columns: number }[]>([]);
  useEffect(() => { fetch("/api/outbound/templates", { cache: "no-store" }).then((r) => r.json()).then((j) => setTpl(j.templates ?? [])).catch(() => {}); }, []);
  async function fromTemplate(id: string) { setBusy(true); const { ok, j } = await post("/api/outbound/templates", { id }); if (ok) router.push(`/outbound/t/${j.table_id}`); else setBusy(false); }
  const name = (t: any) => (t.name === "Untitled table" ? "Untitled" : String(t.name).replace(/ · \d+ \w+( · test)?$/, ""));
  if (!d) return <SkelTable rows={4} />;

  const all: FileRow[] = [
    ...d.own.map((t): FileRow => ({ id: t.id, kind: "table", name: name(t), href: `/outbound/t/${t.id}`, contents: `${Number(t.row_count).toLocaleString("en-US")} rows`, created: t.created_at, modified: t.updated_at ?? t.created_at, favorite: !!t.favorite, active: !!t.active, opened: t.opened_at, workbook: t.workbook, raw: t })),
    ...(d.workbooks ?? []).map((w): FileRow => {
      const ts = d.own.filter((t) => t.workbook === w.name);
      const max = (k: string, f: (a: string, b: string) => boolean) => ts.map((t) => t[k] ?? t.created_at).filter(Boolean).reduce((a: string | null, b: string) => (!a || f(b, a) ? b : a), null);
      return { id: `wb:${w.name}`, kind: "workbook", name: w.name, href: "", contents: `${w.tables} ${w.tables === 1 ? "table" : "tables"}`, created: max("created_at", (a, b) => a < b), modified: max("updated_at", (a, b) => a > b), favorite: false, active: ts.some((t) => t.active), opened: max("opened_at", (a, b) => a > b) };
    }),
    ...saved.map((i): FileRow => ({ id: `sv:${i.id}`, kind: i.kind === "ai" ? "agent" : "recipe", name: i.name, href: i.kind === "ai" ? `/outbound/agents/${i.id}` : "/outbound/recipes", contents: i.used_in?.length ? `Used in ${i.used_in.length} ${i.used_in.length === 1 ? "table" : "tables"}` : i.kind === "ai" ? "Agent" : "Recipe", created: i.created_at ?? i.updated_at, modified: i.updated_at, favorite: !!i.meta?.starred, active: false, opened: null, raw: i })),
  ];
  const f = find.trim().toLowerCase();
  // Tables and folders by default: agents and recipes live on Saved columns, here only when picked.
  let rows = all.filter((r) => (type === "all" ? r.kind === "table" || r.kind === "workbook" : r.kind === type) && (!f || r.name.toLowerCase().includes(f)));
  if (wb) rows = rows.filter((r) => r.kind === "table" && r.workbook === wb);
  else if (type === "all" || type === "table") rows = rows.filter((r) => !(r.kind === "table" && r.workbook && type === "all"));  // tables in a workbook sit inside it
  if (tab === "active") rows = rows.filter((r) => r.active);
  if (tab === "fav") rows = rows.filter((r) => r.favorite);
  if (tab === "recent") rows = rows.filter((r) => r.opened).sort((a, b) => String(b.opened).localeCompare(String(a.opened))).slice(0, 15);
  else rows = [...rows].sort((a, b) => {
    const k = sort.by === "created" ? [a.created, b.created] : sort.by === "modified" ? [a.modified, b.modified] : sort.by === "name" ? [a.name.toLowerCase(), b.name.toLowerCase()] : [a.contents, b.contents];
    const c = String(k[0] ?? "").localeCompare(String(k[1] ?? ""), undefined, { numeric: true });
    return sort.desc ? -c : c;
  });
  const total = rows.length; if (max && !f && tab === "all" && !wb) rows = rows.slice(0, max);
  const sel = rows.filter((r) => picked.has(r.id));
  const toggle = (id: string) => setPicked((p) => { const n = new Set(p); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  async function star(r: FileRow, on: boolean, quiet = false) {
    if (r.kind === "table") return manage(r.id, "favorite", { on }, quiet);
    if (r.kind === "agent" || r.kind === "recipe") { await post("/api/outbound/saved", { action: "star_step", id: r.id.slice(3), on }); if (!quiet) load(); }
  }
  async function trash(r: FileRow) {
    if (r.kind === "table") return manage(r.id, "trash", {}, true);
    if (r.kind === "agent" || r.kind === "recipe") await post("/api/outbound/saved", { action: "delete", id: r.id.slice(3) });
    if (r.kind === "workbook") for (const t of d!.own.filter((t) => t.workbook === r.name)) await manage(t.id, "trash", {}, true);
  }
  async function bulk(what: "trash" | "fav" | "unfav") {
    setBusy(true);
    for (const r of sel) { if (what === "trash") await trash(r); else if (r.kind !== "workbook") await star(r, what === "fav", true); }
    setPicked(new Set()); setBusy(false); load();
  }
  const head = (by: typeof sort.by, label: string, cls = "") => (
    <th className={`lp-sort ${cls}`} aria-sort={sort.by === by ? (sort.desc ? "descending" : "ascending") : undefined}>
      <button onClick={() => setSort({ by, desc: sort.by === by ? !sort.desc : by !== "name" && by !== "contents" })}>{label}{sort.by === by && tab !== "recent" ? (sort.desc ? " ↓" : " ↑") : ""}</button>
    </th>
  );
  const w = wb ? (d.workbooks ?? []).find((x) => x.name === wb) : null;
  const counts = { active: all.filter((r) => r.active && r.kind === "table").length, fav: all.filter((r) => r.favorite).length };
  return (
    <>
      <Section title={wb ? <><button className="linkbtn" onClick={() => setWb(null)}>Your tables</button> <span className="dim" style={{ fontWeight: 400 }}>›</span> {wb}</> : ({ all: "Your tables", active: "Active", recent: "Recents", fav: "Favorites" } as const)[tab]}>
        <div className="tb-files">
          {max ? <div className="tb-ftabs"><span className="grow" /><NewTableButton /></div> : <div className="tb-ftabs">
            {([["all", "All"], ["active", "Active"], ["recent", "Recents"], ["fav", "Favorites"]] as const).map(([k, l]) => <button key={k} className={tab === k && !wb ? "on" : ""} title={k === "active" ? "Tables with cells running now" : undefined} onClick={() => { setTab(k); setWb(null); setPicked(new Set()); }}>{l}{k === "active" && counts.active ? <span className="dim"> {counts.active}</span> : k === "fav" && counts.fav ? <span className="dim"> {counts.fav}</span> : null}</button>)}
            <span className="grow" />
            <select className="input ob-select lp-type" aria-label="Resource type" value={type} onChange={(e) => { setType(e.target.value as any); setPicked(new Set()); }}>
              <option value="all">Tables and folders</option><option value="table">Tables</option><option value="workbook">Folders</option><option value="agent">Agents</option><option value="recipe">Recipes</option>
            </select>
            <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search tables" placeholder="Search tables..." value={find} onChange={(e) => setFind(e.target.value)} /></span>
            <NewTableButton />
          </div>}
          {sel.length > 0 && <div className="lp-bulk"><b className="small">{sel.length} selected</b>
            <button className="btn small" disabled={busy} onClick={() => bulk("fav")}>☆ Add to favorites</button>
            {sel.some((r) => r.favorite) && <button className="btn small" disabled={busy} onClick={() => bulk("unfav")}>Remove from favorites</button>}
            <button className="btn small danger" disabled={busy} onClick={() => bulk("trash")}>Move to trash</button>
            <button className="btn ghost small" onClick={() => setPicked(new Set())}>Clear</button></div>}
          {w && <div className="tb-wbover">
            <div><span className="tiny dim">Tables</span><b>{w.tables}</b></div><div><span className="tiny dim">Rows</span><b>{(w.rows ?? 0).toLocaleString("en-US")}</b></div>
            <div><span className="tiny dim">Last run</span><b>{w.last_run ? day(w.last_run) : "Not yet"}</b></div><div><span className="tiny dim">Schedules</span><b>{w.schedules}</b></div>
          </div>}
          {!rows.length ? <Empty icon="layers" title={f ? "Nothing matches" : tab === "active" ? "Nothing running" : tab === "fav" ? "No favorites yet" : tab === "recent" ? "Nothing opened yet" : "No files yet"} text={tab === "active" ? "Tables with cells running show here" : tab === "fav" ? "Star a file to keep it here" : undefined} /> : (
            <div className="tcard"><table className="dt ah lp-files"><thead><tr>
              <th style={{ width: 34 }}><input type="checkbox" aria-label="Select all" checked={sel.length === rows.length} ref={(el) => { if (el) el.indeterminate = sel.length > 0 && sel.length < rows.length; }} onChange={(e) => setPicked(e.target.checked ? new Set(rows.map((r) => r.id)) : new Set())} /></th>
              {head("name", "Name")}{head("contents", "Contents")}{head("created", "Created")}{tab === "recent" ? <th>Opened</th> : head("modified", "Last modified")}<th style={{ width: 44 }} />
            </tr></thead>
              <tbody>
                {tab === "all" && !wb && !f && (type === "all" || type === "table") && ([["/outbound/accounts", "All accounts", "Every company found or imported", "building"], ["/outbound/people", "All people", "Every person found or imported", "users"]] as const).map(([href, l, sub, icon]) => <tr key={href} className="tb-pinned">
                  <td><span className="tb-pin" title="Always here"><Icon name={icon} size={13} /></span></td><td><Link className="lnk" href={href}>{l}</Link></td><td className="sub">{sub}</td><td className="sub" /><td className="sub" /><td />
                </tr>)}
                {rows.map((r) => <tr key={r.id} className={picked.has(r.id) ? "lp-on" : ""}>
                  <td><input type="checkbox" aria-label={`Select ${r.name}`} checked={picked.has(r.id)} onChange={() => toggle(r.id)} /></td>
                  <td><span className="lp-name">
                    <span className="lp-kind" title={KIND_LABEL[r.kind]}><Icon name={KIND_ICON[r.kind] as any} size={13} /></span>
                    {renaming?.id === r.id ? <input className="input" autoFocus style={{ maxWidth: 360 }} value={renaming?.name ?? ""} onChange={(e) => setRenaming({ id: r.id, name: e.target.value })} onBlur={() => setRenaming(null)} onKeyDown={(e) => { if (e.key === "Enter") { manage(r.id, "rename", { name: e.currentTarget.value }); setRenaming(null); } if (e.key === "Escape") setRenaming(null); }} />
                      : r.kind === "workbook" ? <button className="linkbtn lnk" onClick={() => { setWb(r.name); setTab("all"); setPicked(new Set()); }}>{r.name}</button> : <Link className="lnk" href={r.href}>{r.name}</Link>}
                    {r.active && <span className="lp-live" title="Cells running"><span className="pl-spin" /></span>}
                    {r.kind !== "workbook" && <button className={`tb-star ${r.favorite ? "on" : ""}`} aria-label={r.favorite ? "Remove from favorites" : "Add to favorites"} title={r.favorite ? "Remove from favorites" : "Add to favorites"} onClick={() => star(r, !r.favorite)}>{r.favorite ? "★" : "☆"}</button>}
                  </span></td>
                  <td className="sub">{r.contents}</td>
                  <td className="sub" title={r.created ? new Date(r.created).toLocaleString("en-US") : ""}>{r.created ? day(r.created) : ""}</td>
                  <td className="sub" title={(tab === "recent" ? r.opened : r.modified) ? new Date((tab === "recent" ? r.opened : r.modified)!).toLocaleString("en-US") : ""}>{ago(tab === "recent" ? r.opened : r.modified)}</td>
                  <td style={{ textAlign: "right", position: "relative" }}>{r.kind === "table" ? <span className="pl-more"><button className="btn ghost small" aria-label={`${r.name} menu`} onClick={(e) => { e.stopPropagation(); setMenu(menu === r.id ? null : r.id); }}><Icon name="dots" size={14} /></button>
                    {menu === r.id && <div className="pl-menu" style={{ top: 30, right: 0 }} onClick={(e) => e.stopPropagation()}><button onClick={() => { setMenu(null); setRenaming({ id: r.id, name: r.raw.name }); }}>Rename</button>
                      {moving?.id === r.id ? <div className="col" style={{ gap: 4, padding: "6px 8px" }}><input className="input" autoFocus list="tb-wbs" placeholder="Folder name" value={moving?.name ?? ""} onChange={(e) => setMoving({ id: r.id, name: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter" && moving?.name.trim()) { manage(r.id, "workbook", { name: moving?.name }); setMoving(null); setMenu(null); } }} /><datalist id="tb-wbs">{(d.workbooks ?? []).map((x) => <option key={x.name} value={x.name} />)}</datalist><button className="btn small primary" disabled={!moving?.name.trim()} onClick={() => { manage(r.id, "workbook", { name: moving?.name }); setMoving(null); setMenu(null); }}>Move</button></div>
                        : <button onClick={() => setMoving({ id: r.id, name: r.workbook ?? "" })}>Move to folder…</button>}
                      {r.workbook && <button onClick={() => { setMenu(null); manage(r.id, "workbook", { name: "" }); }}>Take out of “{r.workbook}”</button>}<button className="danger" onClick={() => { setMenu(null); manage(r.id, "trash"); }}>Move to trash</button></div>}</span> : null}</td>
                </tr>)}
              </tbody></table></div>)}
          {max && total > rows.length && <div className="row" style={{ justifyContent: "flex-end", marginTop: 8 }}><Link className="small" href="/outbound/tables">All {total} tables</Link></div>}
        </div>
      </Section>
      {!max && tpl.length > 0 && <Section title={<>Templates <span className="dim" style={{ fontWeight: 400 }}>{tpl.length}</span></>}>
        <div className="tcard"><table className="dt ah"><thead><tr><th>Template</th><th className="num">Columns</th><th /></tr></thead>
          <tbody>{tpl.map((t) => <tr key={t.id}><td>{t.name}</td><td className="num">{t.columns}</td><td style={{ textAlign: "right" }}><button className="btn small" disabled={busy} onClick={() => fromTemplate(t.id)}>New table from it</button></td></tr>)}</tbody>
        </table></div>
      </Section>}
      {!max && d.runs.length > 0 && <Section title={<>From plays <span className="dim" style={{ fontWeight: 400 }}>latest run each</span></>}>
        <div className="tcard"><table className="dt ah"><thead><tr><th>Play</th><th className="num">Rows</th><th>Run</th><th /></tr></thead>
          <tbody>{d.runs.map((t) => <tr key={t.id}><td><Link className="lnk" href={`/outbound/t/${t.id}`}>{t.play_name}</Link></td><td className="num">{t.row_count.toLocaleString("en-US")}</td><td className="sub">{day(t.created_at)}{t.test ? " · test" : ""}</td><td style={{ textAlign: "right" }}><Link className="small" href={`/outbound/plays/${t.play_id}`}>Open play</Link></td></tr>)}</tbody>
        </table></div>
      </Section>}
    </>
  );
}

const SIGNAL_OPTS: [string, string][] = [["hiring", "Hiring for growth, sales or ops"], ["funding", "Raised money recently"], ["news", "New leader or big news"], ["tech", "Tech they use"]];
const list = (x: string) => x.split(",").map((y) => y.trim()).filter(Boolean);
/** Find accounts' criteria step, pre-filled from the ICP; nothing runs until "Find N accounts". */
function CriteriaForm({ initial, busy, price, onRun, onCancel }: { initial: Criteria; busy: boolean; price: (c: Criteria) => Promise<number | null>; onRun: (c: Criteria, agreed: number) => void; onCancel?: () => void }) {
  const [c, setC] = useState<Criteria>(initial);
  const [txt, setTxt] = useState({ industries: (initial.industries ?? []).join(", "), countries: (initial.countries ?? []).join(", "), titles: (initial.titles ?? []).join(", "), exclude: (initial.exclude ?? []).join(", ") });
  const sig = c.signals ?? [];
  const n = c.limit ?? 40;
  const asked = { ...c, limit: n, industries: list(txt.industries), countries: list(txt.countries), titles: list(txt.titles), exclude: list(txt.exclude) };
  // The most it can cost for this number and these signals; starting it agrees to that.
  const key = JSON.stringify([n, sig]); const [up, setUp] = useState<{ key: string; cents: number | null } | null>(null);
  useEffect(() => { if (!(n >= 1)) return; let on = true; const t = setTimeout(() => { void price(asked).then((cents) => { if (on) setUp({ key, cents }); }); }, 300); return () => { on = false; clearTimeout(t); }; }, [key]);  // eslint-disable-line react-hooks/exhaustive-deps
  const cents = up?.key === key ? up.cents : null;
  const run = () => { if (cents !== null) onRun(asked, cents); };
  return (
    <div className="card ob-criteria">
      <div className="spread"><b>Who to look for</b><Link className="small" href={ICP_HREF} title="Change the defaults every search and play starts from">From your ICP · edit defaults</Link></div>
      <div className="ob-crit-grid">
        <label><span>Industry</span><input aria-label="B2B SaaS, Professional services" className="input" value={txt.industries} placeholder="Industries" onChange={(e) => setTxt({ ...txt, industries: e.target.value })} /></label>
        <label><span>Size (people)</span><span className="row" style={{ gap: 8 }}><input aria-label="Minimum employees" className="input" type="number" min={1} value={c.employees_min ?? ""} onChange={(e) => setC({ ...c, employees_min: Number(e.target.value) || undefined })} /><span className="dim">to</span><input aria-label="Maximum employees" className="input" type="number" min={1} value={c.employees_max ?? ""} onChange={(e) => setC({ ...c, employees_max: Number(e.target.value) || undefined })} /></span></label>
        <label><span>Countries</span><input aria-label="United States, Canada" className="input" value={txt.countries} placeholder="Countries" onChange={(e) => setTxt({ ...txt, countries: e.target.value })} /></label>
        <label><span>Who to reach</span><input aria-label="Head of Operations, Legal Counsel" className="input" value={txt.titles} placeholder="Job titles" onChange={(e) => setTxt({ ...txt, titles: e.target.value })} /></label>
        <label className="wide"><span>Signals to check</span><CheckChips label="Signals to check" value={sig} onChange={(signals) => setC({ ...c, signals })} options={SIGNAL_OPTS.map(([value, label]) => ({ value, label }))} /></label>
        <label><span>Leave out</span><input aria-label="Competitors, Existing customers" className="input" value={txt.exclude} placeholder="Who to leave out" onChange={(e) => setTxt({ ...txt, exclude: e.target.value })} /></label>
        <label><span>How many</span><input aria-label="How many" className="input" type="number" min={1} step={1} value={n || ""} onChange={(e) => setC({ ...c, limit: Math.floor(Number(e.target.value)) || 0 })} /></label>
      </div>
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
        {onCancel && <button className="btn ghost" onClick={onCancel}>Cancel</button>}
        {cents !== null && cents > 0 && <span className="small dim" title="The most it can cost. It stops as soon as it has enough">up to ${(cents / 100).toFixed(2)}</span>}
        <button className="btn primary" disabled={busy || cents === null} onClick={run} title="Checks each company against these, finds the person and their email. Nothing is saved until you keep it.">{busy ? "Starting…" : `Find ${n} accounts`}</button>
      </div>
    </div>
  );
}

/** Tables: your tables, and + New table with every way to start one. A new table opens with that
 *  source in its Add rows panel, so finding people or companies, planning a list and importing all happen in the table. */
function FindStart({ s }: { s: any; list: boolean }) {
  return (
    <div className="ob-findpage">
      <PageHeader title="Tables" sub="Find people and companies, plan a list, or bring your own, in a table" />
      {!s.setup?.done && <div className="ob-next ob-banner"><span className="grow small">Finish setup so plays can run and messages get written · about 5 minutes</span><Link className="btn small" href="/outbound/setup">Finish setup</Link></div>}
      <div style={{ marginTop: 12 }}><Tables /></div>
    </div>
  );
}

/** + New table ▾: a blank table, or one opening with a source ready (find people, plan a list, import…). */
export function NewTableButton() {
  const router = useRouter();
  const [open, setOpen] = useState(false); const [busy, setBusy] = useState(false);
  useEffect(() => { if (!open) return; const c = () => setOpen(false); addEventListener("click", c); return () => removeEventListener("click", c); }, [open]);
  async function start(source?: string) {
    setBusy(true); setOpen(false);
    // Always the one empty draft: no new "Untitled table" per click; it stays out of the
    // lists until it has rows.
    const { ok, j } = await post("/api/outbound/tables", { draft: true });
    if (ok) router.push(`/outbound/t/${j.table_id}${source ? `?source=${source}` : ""}`); else setBusy(false);
  }
  return (
    <span className="pl-more" onClick={(e) => e.stopPropagation()}>
      <button className="btn" disabled={busy} onClick={() => setOpen(!open)}><Icon name="plus" size={14} />{busy ? "Opening…" : "New table"}<Icon name="down" size={13} /></button>
      {open && <div className="pl-menu tb-newmenu" style={{ right: 0, left: "auto" }}>
        <button onClick={() => start()}><Icon name="table" size={14} /><span className="col" style={{ gap: 0 }}><span>Blank table</span><span className="tiny dim">Choose how to fill it next</span></span></button>
        {ROW_SOURCES.map((g) => <div key={g.group} className="col"><span className="tb-menuhead">{g.group}</span>
          {g.items.map(([k, l, sub, icon]) => <button key={k} onClick={() => start(k)}><Icon name={icon as any} size={14} /><span className="col" style={{ gap: 0, minWidth: 0 }}><span>{l}</span><span className="tiny dim">{sub}</span></span></button>)}</div>)}
      </div>}
    </span>
  );
}

/** Old links (Find people, Find companies, Plan a list): a new table opens with that source ready. */
export function NewTableFrom({ source }: { source: string }) {
  if (source === "template") return <PickTemplate />;
  return <NewTableGo source={source} />;
}
function NewTableGo({ source }: { source: string }) {
  const router = useRouter(); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { post("/api/outbound/tables", { draft: true }).then(({ ok, j }) => (ok ? router.replace(`/outbound/t/${j.table_id}${source === "blank" ? "" : `?${source === "chat" ? "assistant=1" : `source=${source}`}`}`) : setErr(j.error ?? "Couldn't open a table"))); }, [source]); // eslint-disable-line react-hooks/exhaustive-deps
  return err ? <ErrorLine>{err}</ErrorLine> : <SkelTable rows={6} />;
}

/** Home › "Use a lead list template": the templates to pick from; one click makes the table. */
function PickTemplate() {
  const router = useRouter();
  const [tpl, setTpl] = useState<{ id: string; name: string; columns: number }[] | null>(null); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch("/api/outbound/templates", { cache: "no-store" }).then((r) => r.json()).then((j) => setTpl(j.templates ?? [])).catch(() => setTpl([])); }, []);
  async function use(id: string) { setBusy(true); const { ok, j } = await post("/api/outbound/templates", { id }); if (ok) router.push(`/outbound/t/${j.table_id}`); else { setBusy(false); setErr(j.error ?? "Couldn't make the table"); } }
  return (
    <div className="pgnarrow">
      <PageHeader title="Use a lead list template" sub="A table with the columns and steps already set up" back={["/outbound", "Home"]} />
      {err && <ErrorLine>{err}</ErrorLine>}
      {!tpl ? <SkelTable rows={3} /> : !tpl.length
        ? <Empty icon="layers" title="No templates yet" text="Save any table's columns as a template from its menu, then it shows here." action={<Link className="btn primary" href="/outbound/new">Start a blank table</Link>} />
        : <div className="col" style={{ gap: 6 }}>{tpl.map((t, i) => <button key={t.id} autoFocus={i === 0} className="ob-pick ob-pick2 tb-item" disabled={busy} onClick={() => use(t.id)}>
            <span className="ob-pi t-n"><Icon name="layers" size={15} /></span><span className="col" style={{ gap: 1, flex: 1 }}><span>{t.name}</span><span className="tiny dim">{t.columns} columns</span></span><span className="btn small">Use</span></button>)}</div>}
    </div>
  );
}

/** Home's start cards: Find leads ▾, Import data ▾, Blank table, LinkedIn automation ▾, More ▾. A card
 *  with a menu opens it; the rest start a table with that source ready. */
const START: { key: string; title: string; sub: string; icon: string; menu?: [string, string, string][] }[] = [
  { key: "find", title: "Find leads", sub: "Find people, Find companies, Google Search and more.", icon: "search", menu: [["/outbound/find/people", "Find people", "users"], ["/outbound/find/companies", "Find companies", "building"], ["plan", "Plan a list", "radar"], ["google", "Google search results", "search"], ["maps", "Local businesses", "radar"]] },
  { key: "import", title: "Import data", sub: "Import CSV / XLSX, HubSpot Import, Salesforce Import and…", icon: "out", menu: [["file", "Import CSV / XLSX", "file"], ["crm", "HubSpot Import", "list"], ["crm", "Salesforce Import", "list"], ["paste", "Paste a list", "list"], ["webhook", "Webhook", "plug"]] },
  { key: "blank", title: "Blank table", sub: "Start with an empty table", icon: "table" },
  { key: "linkedin", title: "LinkedIn automation", sub: "HeyReach, Gojiberry, Expandi, Waalaxy and…", icon: "send", menu: [["heyreach", "HeyReach", "send"], ["li:gojiberry", "Gojiberry", "send"], ["li:expandi", "Expandi", "send"], ["li:waalaxy", "Waalaxy", "send"], ["li:dripify", "Dripify", "send"], ["li:lemlist", "lemlist", "send"]] },
  { key: "more", title: "More", sub: "Instagram Search, Post Engagements, Meta Ads and…", icon: "dots", menu: [["instagram", "Instagram Search", "image"], ["post", "Post Engagements", "chat"], ["meta_ads", "Meta Ads", "megaphone"], ["jobs", "Companies hiring", "users"], ["apify", "Apify Scraper", "zap"], ["luma", "Luma Event", "calendar"], ["template", "Use a template", "layers"]] },
];
export function StartCards() {
  const router = useRouter();
  const [open, setOpen] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  useEffect(() => { if (!open) return; const c = () => setOpen(null); addEventListener("click", c); return () => removeEventListener("click", c); }, [open]);
  const [tpl, setTpl] = useState<{ id: string; name: string; columns: number }[] | null>(null);
  async function go(target: string) {
    setOpen(null);
    if (target.startsWith("/")) return router.push(target);
    if (target === "template") { setTpl([]); fetch("/api/outbound/templates", { cache: "no-store" }).then((r) => r.json()).then((j) => setTpl(j.templates ?? [])).catch(() => {}); return; }
    setBusy(true);
    const { ok, j } = await post("/api/outbound/tables", { draft: true });
    if (ok) router.push(`/outbound/t/${j.table_id}${target === "blank" ? "" : `?source=${target}`}`); else setBusy(false);
  }
  return (
    <div className="tb-start" onClick={(e) => e.stopPropagation()}>
      {START.map((c) => <span key={c.key} className="pl-more">
        <button type="button" className="tb-startcard" disabled={busy} onClick={() => (c.menu ? setOpen(open === c.key ? null : c.key) : go(c.key))}>
          <span className="ob-pi t-n"><Icon name={c.icon as any} size={15} /></span>
          <span className="col" style={{ gap: 2, minWidth: 0 }}><b className="small">{c.title}</b><span className="tiny dim">{c.sub}</span></span>
        </button>
        {open === c.key && c.menu && <div className="pl-menu tb-newmenu" style={{ left: 0, top: "calc(100% + 4px)" }}>{c.menu.map(([t, l, icon]) => <button key={l} onClick={() => go(t)}><Icon name={icon as any} size={14} /><span>{l}</span></button>)}</div>}
      </span>)}
      {tpl && <Modal onClose={() => setTpl(null)}>
        <div className="col" style={{ gap: 12 }}>
          <b>Use a template</b>
          {!tpl.length ? <span className="small dim" title="Save a table's columns as a template from its menu">No templates yet.</span>
            : <div className="col" style={{ gap: 4 }}>{tpl.map((t) => <button key={t.id} className="ob-pick ob-pick2 tb-item" disabled={busy} onClick={async () => { setBusy(true); const { ok, j } = await post("/api/outbound/templates", { id: t.id }); if (ok) router.push(`/outbound/t/${j.table_id}`); else setBusy(false); }}>
              <span className="ob-pi t-n"><Icon name="layers" size={15} /></span><span className="col" style={{ gap: 1, flex: 1 }}><span>{t.name}</span><span className="tiny dim">{t.columns} columns</span></span></button>)}</div>}
          <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => setTpl(null)}>Close</button></div>
        </div>
      </Modal>}
    </div>
  );
}
