"use client";
// Recipes: the list (Last opened by me, Owner, Status, References, Tags, Cost
// per run), New recipe (name and description, then its steps), the drawer (Information, activity, Inputs, Steps,
// Outputs, Edit configuration, View runs) and edit mode: a draft run on real and test inputs, with steps that send held
// back, until Review changes › Publish.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { post } from "@/components/outbound-agent";
import { useSaved, STEP_TAG, type Saved } from "@/components/table-saved";
import { Empty } from "@/components/ui";
import { cents } from "@/lib/money";

type RInput = { key: string; name: string; type: "text" | "number" | "yesno"; required: boolean };
type RStep = { key: string; name: string; kind: string; config: any; run_condition: string | null };
type RSpec = { columns: RStep[]; inputs: RInput[]; outputs: string[] };
type RTest = { id: string; source: "test" | "real"; inputs: Record<string, string>; steps: { key: string; name: string; status: string; display: string }[]; at: string };
type RDraft = { name: string; description: string; spec: RSpec; tests: RTest[] };
type Recipe = { id: string; name: string; description: string; tags: string[]; status: "draft" | "live"; version: number; created_by: string | null; created_at: string; updated_at: string; spec: RSpec; draft: RDraft | null;
  cost: { credits: number; usage: boolean }; draft_cost: { credits: number; usage: boolean } | null; activity: { rows: number; last: string | null }; used_in: { table_id: string; table: string; column: string }[] };

const TYPE_LABEL = { text: "Text", number: "Number", yesno: "Yes / no" };
const day = (s?: string | null) => (s ? new Date(s).toLocaleDateString("en-US", { day: "numeric", month: "short", year: "numeric" }) : "");
const stamp = (s?: string | null) => (s ? new Date(s).toLocaleString("en-US", { day: "2-digit", month: "2-digit", year: "numeric", hour: "numeric", minute: "2-digit", second: "2-digit" }) : "");
function ago(s?: string | null) {
  if (!s) return "—";
  const m = Math.round((Date.now() - new Date(s).getTime()) / 60000);
  if (m < 1) return "just now"; if (m < 60) return `${m} min ago`;
  const h = Math.round(m / 60); if (h < 24) return `about ${h} ${h === 1 ? "hour" : "hours"} ago`;
  const d = Math.round(h / 24); return d < 30 ? `${d} ${d === 1 ? "day" : "days"} ago` : day(s);
}
const costWords = (c?: { credits: number; usage: boolean } | null) => (!c || !c.credits ? "Free" : cents(c.credits, "run"));
const costHover = (c?: { credits: number; usage: boolean } | null) => (c?.usage ? "Usual cost. A waterfall stops at the first find, so most rows cost less." : "Usual cost per row; steps on your own Claude are free");
const slug = (s: string) => s.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "").replace(/^(\d)/, "c_$1").slice(0, 40) || "x";

// ---- Recipes list ------------------------------------------------------------------------------------------------
export function RecipesPage() {
  const router = useRouter();
  const [k, setK] = useState(0); const d = useSaved(k);
  const [tab, setTab] = useState<"all" | "recent" | "fav">("all"); const [find, setFind] = useState(""); const [by, setBy] = useState("");
  const [open, setOpen] = useState<string | null>(null); const [making, setMaking] = useState(false); const [menu, setMenu] = useState<string | null>(null);
  const all = useMemo(() => (d?.items ?? []).filter((i) => i.kind === "step" && !i.deleted_at), [d]);
  const owners = [...new Set(all.map((i) => i.created_by).filter(Boolean) as string[])];
  const items = useMemo(() => {
    let x = all.filter((i) => (!by || i.created_by === by) && (!find.trim() || `${i.name} ${i.meta?.description ?? ""} ${(i.meta?.tags ?? []).join(" ")}`.toLowerCase().includes(find.trim().toLowerCase())));
    if (tab === "fav") x = x.filter((i) => i.meta?.starred);
    if (tab === "recent") x = x.filter((i) => i.opened_by_me).sort((a, b) => String(b.opened_by_me).localeCompare(String(a.opened_by_me))).slice(0, 10);
    return x;
  }, [all, by, find, tab]);
  async function act(action: string, id: string, extra: Record<string, any> = {}) { setMenu(null); const { ok, j } = await post("/api/outbound/saved", { action, id, ...extra }); if (!ok) alert(j.error); setK((x) => x + 1); }
  return (
    <div className="ag-page">
      {/* Title first, tabs under it. */}
      <div className="ag-head"><span className="ag-title"><Icon name="layers" size={18} /><b>Recipes</b></span><span className="small dim">Steps you add to any table as one column.</span><span className="grow" />
        <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search recipes" placeholder="Search" value={find} onChange={(e) => setFind(e.target.value)} /></span>
        <button className="btn" onClick={() => setMaking(true)}><Icon name="plus" size={14} />New recipe</button></div>
      <div className="tb-ftabs" style={{ marginBottom: 8 }}>{([["all", "All"], ["recent", "Recents"], ["fav", "Favorites"]] as const).map(([k2, l]) => <button key={k2} className={tab === k2 ? "on" : ""} onClick={() => setTab(k2)}>{l}</button>)}</div>
      {owners.length > 1 && <div className="row" style={{ marginBottom: 8 }}><select className="input ob-select" style={{ width: "auto" }} aria-label="Owner" value={by} onChange={(e) => setBy(e.target.value)}><option value="">Owner: all</option>{owners.map((o) => <option key={o} value={o}>{o}</option>)}</select></div>}
      {!d ? <span className="small dim">Loading…</span> : !items.length ? <Empty icon="layers" title={tab === "fav" ? "No favorites yet" : tab === "recent" ? "Nothing opened yet" : "No recipes yet"} text="Steps you can call from any table as a single column." action={tab === "all" ? <button className="btn" onClick={() => setMaking(true)}><Icon name="plus" size={13} />New recipe</button> : undefined} /> : (
        <div className="tcard"><table className="dt ah"><thead><tr><th style={{ width: 34 }} /><th>Name</th><th>Last opened by me</th><th>Status</th><th>Used in</th><th>Cost per run</th><th style={{ width: 48 }}>Actions</th></tr></thead>
          <tbody>{items.map((i) => <tr key={i.id} className="click" onClick={() => setOpen(i.id)}>
            <td onClick={(e) => e.stopPropagation()}><button className={`tb-star ${i.meta?.starred ? "on" : ""}`} aria-label="Star" onClick={() => act("star_step", i.id, { on: !i.meta?.starred })}>{i.meta?.starred ? "★" : "☆"}</button></td>
            <td style={{ maxWidth: 300 }}><b>{i.name}</b>{i.meta?.description && <div className="tiny dim ob-ellip">{i.meta.description}</div>}</td>
            <td className="dim">{ago(i.opened_by_me)}</td>
            <td><span className="row" style={{ gap: 6, flexWrap: "nowrap" }}>{i.status === "draft" ? <span className="tag warn">Draft</span> : <span className="tag good">Active</span>}{i.editing && i.status !== "draft" && <span className="ag-editing">Editing</span>}</span></td>
            <td className="dim">{i.used_in.length ? `Used in ${i.used_in.length} ${i.used_in.length === 1 ? "table" : "tables"}` : "Not in use"}</td>
            <td><span className="tiny dim" title={costHover(i.cost)}>{costWords(i.cost)}</span></td>
            <td onClick={(e) => e.stopPropagation()}><span className="ob-menu"><button className="btn ghost small" aria-label="Actions" onClick={() => setMenu(menu === i.id ? null : i.id)}><Icon name="dots" size={14} /></button>
              {menu === i.id && <span className="ob-menu-pop">
                <button onClick={() => router.push(`/outbound/recipes/${i.id}`)}>Edit configuration</button>
                <button onClick={() => { setMenu(null); setOpen(i.id); }}>Details</button>
                {i.status !== "draft" && <button onClick={() => act("publish", i.id, { live: false })} title="Hide it from Add column while you change it">Back to draft</button>}
                <button className="danger" disabled={i.used_in.length > 0} title={i.used_in.length ? "Used in tables: remove those columns first" : undefined} onClick={() => act("delete", i.id)}>Move to trash</button>
              </span>}</span></td></tr>)}</tbody></table></div>)}
      {open && <RecipeDrawer id={open} onClose={() => { setOpen(null); setK((x) => x + 1); }} />}
      {making && <NewRecipe onClose={() => setMaking(false)} onMade={(id) => router.push(`/outbound/recipes/${id}`)} />}
    </div>
  );
}

function NewRecipe({ onClose, onMade }: { onClose: () => void; onMade: (id: string) => void }) {
  const router = useRouter();
  const [name, setName] = useState(""); const [description, setDescription] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const [inTable, setInTable] = useState(false); const [tables, setTables] = useState<{ id: string; name: string }[]>([]); const [t, setT] = useState("");
  useEffect(() => { if (inTable) fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables((j.own ?? []).map((x: any) => ({ id: x.id, name: x.name })))).catch(() => {}); }, [inTable]);
  async function go() { setBusy(true); setErr(null); const { ok, j } = await post("/api/outbound/saved", { action: "new_recipe", name, description }); setBusy(false); if (!ok) return setErr(j.error); onMade(j.id); }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>New recipe</h2>
      <span className="small dim">A set of steps you can call from any table as a single column. Name it now and build its steps next.</span>
      {!inTable ? <>
        <label className="col small" style={{ gap: 4 }}><b>Name</b><input className="input" autoFocus placeholder="Find and verify a work email" value={name} onChange={(e) => setName(e.target.value)} /></label>
        <label className="col small" style={{ gap: 4 }}><b>Description (optional)</b><textarea className="input" rows={2} placeholder="What it takes in, what it gives back." value={description} onChange={(e) => setDescription(e.target.value)} /></label>
        {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
        <div className="row" style={{ gap: 8 }}><button className="linkbtn small" onClick={() => setInTable(true)} title="Add the columns in a table, then pick Save as recipe from a column's menu">Save columns from a table instead</button><span className="grow" />
          <button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !name.trim()} onClick={go}>{busy ? "Creating…" : "Create"}</button></div>
      </> : <>
        <select className="input ob-select" aria-label="Table" value={t} onChange={(e) => setT(e.target.value)}><option value="">Pick a table</option>{tables.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select>
        <span className="tiny dim">There: a column&apos;s menu › Save as recipe.</span>
        <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={() => setInTable(false)}>Back</button><button className="btn primary" disabled={!t} onClick={() => router.push(`/outbound/t/${t}`)}>Open the table</button></div>
      </>}
    </Modal>
  );
}

function useRecipe(id: string, key = 0) {
  const [r, setR] = useState<Recipe | null>(null); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { post("/api/outbound/saved", { action: "recipe", id }).then(({ ok, j }) => (ok ? setR(j) : setErr(j.error))); }, [id, key]);
  return { r, err };
}

// ---- Drawer (row click) ------------------------------------------------------------------------------------------------
function RecipeDrawer({ id, onClose }: { id: string; onClose: () => void }) {
  const router = useRouter();
  const [k, setK] = useState(0); const { r, err } = useRecipe(id, k);
  const [runs, setRuns] = useState<{ table_id: string; table: string; column: string; status: string; display: string; updated_at: string }[] | null>(null);
  const [tags, setTags] = useState<string | null>(null);
  async function saveTags() { if (tags === null) return; await post("/api/outbound/saved", { action: "recipe_meta", id, tags: tags.split(",") }); setTags(null); setK((x) => x + 1); }
  async function viewRuns() { const { ok, j } = await post("/api/outbound/saved", { action: "runs", id }); if (ok) setRuns(j.runs); }
  return (
    <aside className="ag-drawer" role="dialog" aria-label={r?.name ?? "Recipe"}>
      <div className="spread"><b>{r?.name ?? "Loading recipe…"}</b><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={13} /></button></div>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      {r && <>
        {r.description && <span className="small dim">{r.description}</span>}
        <b className="small">Information</b>
        <div className="ag-kv small"><span className="dim">Status</span><span>{r.status === "draft" ? "Draft" : "Active"}{r.draft && r.status !== "draft" && <span className="ag-editing" style={{ marginLeft: 6 }}>Editing</span>}</span>
          <span className="dim">Recipe type</span><span>Your workspace</span>
          <span className="dim">Estimated cost</span><span className="dim" title={costHover(r.cost)}>{costWords(r.cost)}</span>
          <span className="dim">Who can edit</span><span>Editors and above</span>
          <span className="dim">Owner</span><span className="ob-ellip">{r.created_by ?? ""}</span>
          <span className="dim">Created at</span><span>{stamp(r.created_at)}</span>
          <span className="dim">Tags</span>{tags === null ? <button className="linkbtn small" style={{ justifySelf: "start" }} onClick={() => setTags(r.tags.join(", "))}>{r.tags.length ? r.tags.join(", ") : "+ Add tags"}</button>
            : <input className="input" autoFocus aria-label="Tags, separated by commas" placeholder="enrich, email" value={tags} onChange={(e) => setTags(e.target.value)} onBlur={saveTags} onKeyDown={(e) => e.key === "Enter" && saveTags()} />}</div>
        <b className="small">Recipe activity</b>
        <span className="small dim">{r.activity.rows ? `${r.activity.rows.toLocaleString("en-US")} ${r.activity.rows === 1 ? "row" : "rows"} processed · last ${ago(r.activity.last)}` : "No runs yet. Rows processed by this recipe will be counted here."}</span>
        <b className="small">Inputs</b>{r.spec.inputs.length ? r.spec.inputs.map((x) => <span key={x.key} className="small">{x.name} <span className="tiny dim">{TYPE_LABEL[x.type] ?? "Text"}{x.required ? "" : " · optional"}</span></span>) : <span className="small dim">None</span>}
        <b className="small">Steps</b>{r.spec.columns.length ? r.spec.columns.map((c, n) => <span key={c.key} className="small">{n + 1} {c.name} <span className="ag-tag">{STEP_TAG[c.kind] ?? c.kind}</span></span>) : <span className="small dim">None yet</span>}
        <b className="small">Outputs</b>{r.spec.outputs.length ? r.spec.outputs.map((o) => <code key={o} className="small">{o}</code>) : <span className="small dim">None</span>}
        {r.used_in.length > 0 && <><b className="small">In tables</b>{r.used_in.map((u, n) => <Link key={n} className="small lnk" href={`/outbound/t/${u.table_id}`}>{u.table} · {u.column}</Link>)}</>}
        {runs && <><b className="small">Runs</b>{runs.length ? runs.map((x, n) => <Link key={n} className="small lnk ag-run" href={`/outbound/t/${x.table_id}`}><span className="ob-ellip">{x.table} · {x.display || x.status}</span><span className="tiny dim">{ago(x.updated_at)}</span></Link>) : <span className="small dim">No runs yet</span>}</>}
        <span className="grow" />
        <div className="row" style={{ gap: 8 }}><button className="btn primary small" onClick={() => router.push(`/outbound/recipes/${id}`)}>Edit configuration</button><button className="btn small" onClick={viewRuns} disabled={!!runs}>View runs</button></div>
      </>}
    </aside>
  );
}

// ---- Edit mode (Edit configuration) ------------------------------------------------------------------------------------
const NEW_STEPS: { kind: string; label: string; sub: string }[] = [
  { kind: "ai", label: "Use AI", sub: "Your Claude writes or decides" },
  { kind: "agent", label: "An agent", sub: "One of your agents" },
  { kind: "research", label: "Web research", sub: "Looks it up on the web" },
  { kind: "page", label: "Read a web page", sub: "The text of one page" },
];
export function RecipeEditor({ id }: { id: string }) {
  useRouter();
  const [k, setK] = useState(0); const { r, err: loadErr } = useRecipe(id, k);
  const saved = useSaved(0);
  const agents = (saved?.items ?? []).filter((i) => i.kind === "ai" && !i.deleted_at);
  const [d, setD] = useState<RDraft | null>(null);
  const [state, setState] = useState<"" | "saving" | "saved">(""); const [err, setErr] = useState<string | null>(null);
  const [changes, setChanges] = useState<string[]>([]); const [note, setNote] = useState<string | null>(null);
  const [real, setReal] = useState<{ inputs: Record<string, string>; table: string }[]>([]);
  const [, setMenu] = useState(false); const [sheet, setSheet] = useState(false); const [review, setReview] = useState(false); const [live, setLive] = useState(false);
  const [running, setRunning] = useState(false); const [openStep, setOpenStep] = useState<string | null>(null); const [adding, setAdding] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const loadReview = useCallback(() => post("/api/outbound/saved", { action: "review", id }).then(({ ok, j }) => ok && setChanges(j.changes)), [id]);
  useEffect(() => {
    if (!r) return;
    setD(r.draft ?? { name: r.name, description: r.description, spec: r.spec, tests: [] });
    loadReview();
  }, [r, loadReview]);
  // Edit mode opens with up to 5 rows of real input from the tables that call it.
  useEffect(() => { post("/api/outbound/saved", { action: "recent_inputs", id, n: 5 }).then(({ ok, j }) => { if (ok) { setReal(j.rows); if (j.rows.length) setNote(`Edit mode open with ${j.rows.length} ${j.rows.length === 1 ? "row" : "rows"} of real input.`); } }); }, [id]);
  function change(next: RDraft) {
    setD(next); setState("saving"); setErr(null);
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(async () => {
      const { ok, j } = await post("/api/outbound/saved", { action: "save_draft", id, name: next.name, description: next.description, spec: next.spec });
      if (!ok) { setState(""); return setErr(`Not saved yet: ${j.error}`); }
      setState("saved"); loadReview();
    }, 700);
  }
  if (loadErr) return <div className="ag-page"><Empty icon="layers" title="That recipe is gone" text="It may be in the trash." action={<Link className="btn" href="/outbound/recipes">All recipes</Link>} /></div>;
  if (!r || !d) return <div className="ag-page"><span className="small dim">Loading recipe…</span></div>;
  const spec = d.spec;
  const setSpec = (s: Partial<RSpec>) => change({ ...d, spec: { ...spec, ...s } });
  const setStep = (key: string, p: Partial<RStep>) => setSpec({ columns: spec.columns.map((c) => (c.key === key ? { ...c, ...p } : c)) });
  const taken = new Set([...spec.inputs.map((i) => i.key), ...spec.columns.map((c) => c.key)]);
  const freshKey = (name: string) => { let key = slug(name); for (let n = 2; taken.has(key); n++) key = `${slug(name)}_${n}`; return key; };
  function addInput() { const name = `Input ${spec.inputs.length + 1}`; setSpec({ inputs: [...spec.inputs, { key: freshKey(name), name, type: "text", required: true }] }); }
  function addStep(kind: string) {
    setAdding(false);
    const first = spec.inputs[0]?.key;
    const label = NEW_STEPS.find((x) => x.kind === kind)!.label;
    const key = freshKey(kind === "page" ? "page" : kind === "research" ? "research" : kind === "agent" ? "agent" : "ai");
    const step: RStep = kind === "page" ? { key, name: "Web page", kind: "enrichment", config: { op: "web.scrape", input: { url: first ? `{{${first}}}` : "" } }, run_condition: null }
      : kind === "research" ? { key, name: "Web research", kind: "research", config: { question: "" }, run_condition: null }
      : kind === "agent" ? { key, name: agents[0]?.name ?? "Agent", kind: agents[0]?.web ? "research" : "ai", config: agentConfig(agents[0], {}), run_condition: null }
      : { key, name: label === "Use AI" ? "AI" : label, kind: "ai", config: { prompt: "" }, run_condition: null };
    setSpec({ columns: [...spec.columns, step], outputs: spec.outputs.length ? spec.outputs : [key] });
    setOpenStep(key);
  }
  async function runReal() {
    setRunning(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "test_draft", id, rows: real.map((x) => ({ inputs: x.inputs, source: "real" })) });
    setRunning(false); if (!ok) return setErr(j.error); setD((x) => x && { ...x, tests: j.tests }); setNote(j.credits ? `Ran ${real.length} rows · ${cents(j.credits)}` : `Ran ${real.length} rows`); loadReview();
  }
  async function discard() { setMenu(false); await post("/api/outbound/saved", { action: "discard_draft", id }); setNote("Draft discarded."); setK((x) => x + 1); }
  const refs = [...spec.inputs.map((i) => ({ key: i.key, label: i.name })), ...spec.columns.map((c) => ({ key: c.key, label: c.name }))];
  const ranKeys = new Set(d.tests.flatMap((t) => t.steps.map((s) => s.key)));
  const realLeft = real.filter((x) => !d.tests.some((t) => t.source === "real" && JSON.stringify(t.inputs) === JSON.stringify(x.inputs)));
  const cost = r.draft_cost ?? r.cost;
  return (
    <div className="pl-full ag-editor">
      <div className="ag-edhead">
        <Link className="btn ghost small" href="/outbound/recipes" aria-label="All recipes"><Icon name="back" size={14} /></Link>
        <span className="small dim"><Link className="lnk" href="/outbound/recipes">Recipes</Link> › {d.name}</span>
        <span className="grow" />
        <span className="tiny dim" style={{ minWidth: 60, textAlign: "right" }}>{state === "saving" ? "Saving…" : state === "saved" ? "Draft saved" : ""}</span>
      </div>
      {/* One edit-mode signal with its two actions. */}
      <div className="ag-banner ag-banner2"><span className="grow"><b>Editing recipe</b> · not live until you save it. Steps that send anywhere are held back. <button className="linkbtn small" onClick={() => setLive(true)}>See the live one</button></span>
        <button className="btn small" disabled={!r.draft && !changes.length} onClick={discard}>Discard</button>
        <button className="btn small primary" disabled={!changes.length || state === "saving"} onClick={() => setReview(true)}>Save recipe</button></div>
      {note && <div className="ag-note small"><Icon name="check" size={13} />{note}<button className="btn ghost small" aria-label="Dismiss" onClick={() => setNote(null)}><Icon name="x" size={11} /></button></div>}
      <div className="ag-recols">
        <section className="ag-grid">
          <div className="spread" style={{ padding: "10px 16px" }}>
            <span className="small dim">{d.tests.length + realLeft.length ? `${d.tests.length + realLeft.length} rows` : "No rows yet"}</span>
            <span className="row" style={{ gap: 8 }}>
              {realLeft.length > 0 && spec.columns.length > 0 && <button className="btn small" disabled={running} onClick={runReal}><Icon name="play" size={12} />{running ? "Running…" : `Run ${realLeft.length} real ${realLeft.length === 1 ? "row" : "rows"}`}</button>}
              {cost.credits > 0 && <span className="tiny dim" title={costHover(cost)}>{costWords(cost)}</span>}
              {d.tests.length > 0 && <button className="btn ghost small" onClick={async () => { await post("/api/outbound/saved", { action: "clear_tests", id }); setD((x) => x && { ...x, tests: [] }); }}>Clear test rows</button>}
            </span>
          </div>
          {!spec.inputs.length && !spec.columns.length ? <Empty icon="layers" title="Build its steps" text="Add the inputs it takes, then the steps that use them." action={<button className="btn" onClick={addInput}><Icon name="plus" size={13} />Add input</button>} /> : (
            <div className="ag-gridwrap"><table className="dt ag-rtable"><thead><tr><th>Recipe inputs</th>{spec.inputs.map((i) => <th key={i.key}>{i.name}</th>)}{spec.columns.map((c) => <th key={c.key} className={spec.outputs.includes(c.key) ? "ag-out" : ""} title={spec.outputs.includes(c.key) ? "Sent back to the caller" : "Runs inside the recipe"}>{c.name} <span className="ag-tag">{STEP_TAG[c.kind] ?? c.kind}</span></th>)}</tr></thead>
              <tbody>
                {d.tests.map((t) => <tr key={t.id}><td><span className={`ag-src ${t.source}`}>{t.source === "test" ? <><Icon name="wand" size={11} />Test</> : "Real"}</span></td>{spec.inputs.map((i) => <td key={i.key} className="ob-ellip" style={{ maxWidth: 180 }}>{t.inputs[i.key]}</td>)}
                  {spec.columns.map((c) => { const s = t.steps.find((x) => x.key === c.key); return <td key={c.key} className={`ob-ellip ${s?.status === "done" ? "" : "dim"}`} style={{ maxWidth: 220 }} title={s?.display}>{!s ? (ranKeys.has(c.key) ? "" : "—") : s.display === "Held back" ? <span className="ag-held">Held back</span> : s.display || s.status.replace("_", " ")}</td>; })}</tr>)}
                {realLeft.map((x, n) => <tr key={`r${n}`}><td><span className="ag-src real" title={`From ${x.table}`}>Real</span></td>{spec.inputs.map((i) => <td key={i.key} className="ob-ellip" style={{ maxWidth: 180 }}>{x.inputs[i.key]}</td>)}{spec.columns.map((c) => <td key={c.key} className="dim">—</td>)}</tr>)}
              </tbody></table></div>)}
          {!d.tests.length && !realLeft.length && (spec.inputs.length > 0 || spec.columns.length > 0) && <span className="small dim" style={{ padding: 16 }}>No tables call it yet. Add test inputs to try the draft.</span>}
        </section>
        <aside className="ag-rpanel">
          <div className="ag-rpbody">
            <Link className="small lnk" href="/outbound/recipes">‹ All recipes</Link>
            <input className="ag-name" aria-label="Recipe name" value={d.name} onChange={(e) => change({ ...d, name: e.target.value })} />
            <textarea className="ag-desc ag-descarea" aria-label="Description" rows={2} placeholder="What it takes in, what it gives back." value={d.description} onChange={(e) => change({ ...d, description: e.target.value })} />
            <div className="ag-kv small" style={{ marginTop: 6 }}><span className="dim">Status</span><span>{r.status === "draft" ? "Draft" : "Active"}</span><span className="dim">Estimated cost</span><span className="dim" title={costHover(cost)}>{costWords(cost)}</span><span className="dim">Who can edit</span><span>Editors and above</span><span className="dim">Owner</span><span className="ob-ellip">{r.created_by ?? ""}</span></div>
            <div className="ag-rsec"><b className="small">Inputs</b>
              {spec.inputs.map((x) => <div key={x.key} className="ag-input">
                <div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><input className="input" aria-label="Input name" value={x.name} onChange={(e) => setSpec({ inputs: spec.inputs.map((i) => (i.key === x.key ? { ...i, name: e.target.value } : i)) })} />
                  <select className="input ob-select" style={{ width: 96 }} aria-label="Input type" value={x.type} onChange={(e) => setSpec({ inputs: spec.inputs.map((i) => (i.key === x.key ? { ...i, type: e.target.value as RInput["type"] } : i)) })}>{Object.entries(TYPE_LABEL).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
                  <button className="btn ghost small" aria-label={`Remove ${x.name}`} onClick={() => setSpec({ inputs: spec.inputs.filter((i) => i.key !== x.key) })}><Icon name="x" size={12} /></button></div>
                <label className="row tiny" style={{ gap: 6 }} title="Supplied per row by the table that calls this recipe"><input type="checkbox" checked={x.required} onChange={(e) => setSpec({ inputs: spec.inputs.map((i) => (i.key === x.key ? { ...i, required: e.target.checked } : i)) })} />Required</label></div>)}
              <button className="btn small ghost" style={{ alignSelf: "stretch" }} onClick={addInput}>+ Add input</button></div>
            <div className="ag-rsec"><b className="small">Steps</b>
              {spec.columns.map((c, n) => <div key={c.key} className="ag-input">
                <button className="ag-stephead" onClick={() => setOpenStep(openStep === c.key ? null : c.key)}><span className="dim">{n + 1}</span><span className="grow ob-ellip" style={{ textAlign: "left" }}>{c.name}</span><span className="ag-tag">{STEP_TAG[c.kind] ?? c.kind}</span><Icon name="chevron" size={11} /></button>
                {openStep === c.key && <StepEdit step={c} refs={refs.filter((x) => x.key !== c.key)} agents={agents} live={r.spec.columns.some((x) => x.key === c.key && x.kind === c.kind)} onChange={(p) => setStep(c.key, p)}
                  onRemove={() => setSpec({ columns: spec.columns.filter((x) => x.key !== c.key), outputs: spec.outputs.filter((o) => o !== c.key) })} />}
              </div>)}
              <span className="ob-menu" style={{ alignSelf: "stretch" }}><button className="btn small ghost" style={{ width: "100%" }} disabled={!spec.inputs.length} title={spec.inputs.length ? undefined : "Add an input first"} onClick={() => setAdding(!adding)}>+ Add step</button>
                {adding && <span className="ob-menu-pop ag-up" style={{ left: 0, right: 0 }}>{NEW_STEPS.map((x) => <button key={x.kind} disabled={x.kind === "agent" && !agents.length} onClick={() => addStep(x.kind)}>{x.label} <span className="tiny dim">· {x.sub}</span></button>)}</span>}</span></div>
            <div className="ag-rsec"><div className="spread"><b className="small" title="Only these values reach the calling table. The other steps still run inside the recipe.">Outputs</b><span className="tiny dim">All outputs ({spec.outputs.length} of {spec.columns.length})</span></div>
              {spec.columns.map((c) => <label key={c.key} className="ag-stepline"><input type="checkbox" checked={spec.outputs.includes(c.key)} onChange={(e) => setSpec({ outputs: e.target.checked ? [...spec.outputs, c.key] : spec.outputs.filter((o) => o !== c.key) })} /><span className="grow ob-ellip">{c.name}</span></label>)}
              {!spec.columns.length && <span className="tiny dim">Steps you add show here.</span>}</div>
            {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
          </div>
          <div className="ag-rpfoot">
            <button className="btn small ghost" disabled={!spec.columns.length} title={spec.columns.length ? undefined : "Add a step first"} onClick={() => setSheet(true)}>+ Add test inputs</button><span className="grow" />
          </div>
        </aside>
      </div>
      {sheet && <TestSheet id={id} inputs={spec.inputs} onClose={() => setSheet(false)} onRan={(tests, credits) => { setSheet(false); setD((x) => x && { ...x, tests }); setNote(credits ? `Test run · ${cents(credits)}` : "Test run done."); loadReview(); }} />}
      {review && <ReviewModal id={id} changes={changes} onClose={() => setReview(false)} onPublished={(n) => { setReview(false); setNote(n ? `Published. ${n} ${n === 1 ? "column" : "columns"} in your tables now use it.` : "Published."); setK((x) => x + 1); }} />}
      {live && <Modal onClose={() => setLive(false)}>
        <h2 style={{ margin: 0 }}>{r.name} <span className="small dim" style={{ fontWeight: 400 }}>· live, v{r.version}</span></h2>
        <b className="small">Inputs</b>{r.spec.inputs.length ? r.spec.inputs.map((x) => <span key={x.key} className="small">{x.name}{x.required ? "" : <span className="dim"> · optional</span>}</span>) : <span className="small dim">None</span>}
        <b className="small">Steps</b>{r.spec.columns.length ? r.spec.columns.map((c, n) => <span key={c.key} className="small">{n + 1} {c.name} <span className="ag-tag">{STEP_TAG[c.kind] ?? c.kind}</span></span>) : <span className="small dim">None yet</span>}
        <b className="small">Outputs</b>{r.spec.outputs.length ? r.spec.outputs.map((o) => <code key={o} className="small">{o}</code>) : <span className="small dim">None</span>}
        <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={() => setLive(false)}>Close</button></div>
      </Modal>}
    </div>
  );
}

/** An agent as a recipe step: its prompt with the step's inputs filled in; at run time it reads the agent itself. */
function agentConfig(a: Saved | undefined, map: Record<string, string>) {
  if (!a) return { prompt: "" };
  const prompt = String(a.prompt ?? "").replace(/\{\{\s*([A-Za-z0-9_]+)((?:\.[A-Za-z0-9_]+)*)\s*\}\}/g, (m, n) => (map[n] ? `{{${map[n]}}}` : m));
  const inputs = Object.fromEntries(Object.entries(map).filter(([, v]) => v).map(([k2, v]) => [k2, `{{${v}}}`]));
  return a.web ? { saved_id: a.id, inputs, question: prompt } : { saved_id: a.id, inputs, prompt };
}

function StepEdit({ step, refs, agents, live, onChange, onRemove }: { step: RStep; refs: { key: string; label: string }[]; agents: Saved[]; live: boolean; onChange: (p: Partial<RStep>) => void; onRemove: () => void }) {
  const c = step.config ?? {};
  const field = step.kind === "ai" && !c.saved_id ? "prompt" : step.kind === "research" && !c.saved_id ? "question" : null;
  const insert = (k2: string) => field && onChange({ config: { ...c, [field]: `${c[field] ?? ""}${String(c[field] ?? "").endsWith(" ") || !c[field] ? "" : " "}{{${k2}}}` } });
  const agent = c.saved_id ? agents.find((a) => a.id === c.saved_id) : null;
  const amap: Record<string, string> = Object.fromEntries(Object.entries<string>(c.inputs ?? {}).map(([k2, v]) => [k2, String(v).replace(/^\{\{|\}\}$/g, "")]));
  return (
    <div className="col" style={{ gap: 6, marginTop: 6 }}>
      <input className="input" aria-label="Step name" value={step.name} onChange={(e) => onChange({ name: e.target.value })} />
      {field && <>
        <textarea className="input" rows={4} aria-label={field === "prompt" ? "What the AI should do" : "What to look up"} placeholder={field === "prompt" ? "Say what it should do. Insert the values it reads below." : "What to look up on the web"} value={c[field] ?? ""} onChange={(e) => onChange({ config: { ...c, [field]: e.target.value } })} />
        <div className="lf-chips">{refs.map((x) => <button key={x.key} type="button" className="lf-chip ag-inchip" onClick={() => insert(x.key)} title="Insert">{x.label}</button>)}</div>
      </>}
      {c.saved_id && <>
        <select className="input ob-select" aria-label="Agent" value={c.saved_id} onChange={(e) => { const a = agents.find((x) => x.id === e.target.value); onChange({ name: a?.name ?? step.name, kind: a?.web ? "research" : "ai", config: agentConfig(a, {}) }); }}>{agents.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select>
        {(agent?.inputs ?? []).map((x) => <label key={x} className="ob-map tiny"><span>{agent?.meta?.inputs?.[x]?.label || x}</span><select className="input ob-select" style={{ width: "auto", maxWidth: 160 }} value={amap[x] ?? ""} onChange={(e) => onChange({ config: agentConfig(agent!, { ...amap, [x]: e.target.value }) })}><option value="">Pick</option>{refs.map((r2) => <option key={r2.key} value={r2.key}>{r2.label}</option>)}</select></label>)}
      </>}
      {step.kind === "enrichment" && c.op === "web.scrape" && <label className="ob-map tiny"><span>Link from</span><select className="input ob-select" style={{ width: "auto", maxWidth: 160 }} value={String(c.input?.url ?? "").replace(/^\{\{|\}\}$/g, "")} onChange={(e) => onChange({ config: { ...c, input: { url: e.target.value ? `{{${e.target.value}}}` : "" } } })}><option value="">Pick</option>{refs.map((r2) => <option key={r2.key} value={r2.key}>{r2.label}</option>)}</select></label>}
      {!field && !c.saved_id && !(step.kind === "enrichment" && c.op === "web.scrape") && <span className="tiny dim">{live ? "Set in the table it was saved from" : ""}</span>}
      {step.kind === "action" && <span className="tiny dim">Held back while you edit</span>}
      <button className="linkbtn tiny" style={{ alignSelf: "flex-start", color: "var(--er)" }} onClick={onRemove}>Remove step</button>
    </div>
  );
}

/** Add test inputs: values you type, or inputs a table already gave it. Test rows live in the draft. */
function TestSheet({ id, inputs, onClose, onRan }: { id: string; inputs: RInput[]; onClose: () => void; onRan: (tests: RTest[], credits: number) => void }) {
  const [tab, setTab] = useState<"manual" | "recent">("manual"); const [vals, setVals] = useState<Record<string, string>>({});
  const [recent, setRecent] = useState<{ inputs: Record<string, string>; table: string }[] | null>(null); const [pick, setPick] = useState<number[]>([]);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { if (tab === "recent" && !recent) post("/api/outbound/saved", { action: "recent_inputs", id, n: 10 }).then(({ ok, j }) => setRecent(ok ? j.rows : [])); }, [tab, recent, id]);
  async function run() {
    setBusy(true); setErr(null);
    const rows = tab === "manual" ? [{ inputs: vals, source: "test" }] : pick.map((i) => ({ inputs: recent![i].inputs, source: "test" }));
    const { ok, j } = await post("/api/outbound/saved", { action: "test_draft", id, rows });
    setBusy(false); if (!ok) return setErr(j.error); onRan(j.tests, j.credits);
  }
  const ready = tab === "manual" ? inputs.every((i) => !i.required || vals[i.key]?.trim()) : pick.length > 0;
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Add test inputs</h2>
      <span className="small dim" title="Test rows land in the draft you are editing and are thrown away with it.">Run this recipe on values you type, or on inputs it already had.</span>
      <div className="tb-ftabs">{([["manual", "Manual"], ["recent", "Recent inputs"]] as const).map(([k2, l]) => <button key={k2} className={tab === k2 ? "on" : ""} onClick={() => setTab(k2)}>{l}</button>)}</div>
      {tab === "manual" ? (inputs.length ? inputs.map((i) => <label key={i.key} className="col small" style={{ gap: 4 }}><span title="Supplied per row by the table that calls this recipe">{i.name}</span><input className="input" placeholder={i.required ? "Required" : "Optional"} value={vals[i.key] ?? ""} onChange={(e) => setVals({ ...vals, [i.key]: e.target.value })} /></label>) : <span className="small dim">It takes no inputs.</span>)
        : !recent ? <span className="small dim">Loading…</span> : !recent.length ? <span className="small dim">No table has called it yet.</span>
          : <div className="ag-steplist">{recent.map((x, n) => <label key={n} className="ag-stepline"><input type="checkbox" checked={pick.includes(n)} onChange={(e) => setPick(e.target.checked ? [...pick, n] : pick.filter((p) => p !== n))} /><span className="grow ob-ellip">{inputs.map((i) => x.inputs[i.key]).filter(Boolean).join(" · ")}</span><span className="tiny dim">{x.table}</span></label>)}</div>}
      <span className="tiny dim">Steps run here cost what they would live, on a few rows. Steps that send are held back.</span>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !ready} onClick={run}><Icon name="play" size={12} />{busy ? "Running…" : "Run"}</button></div>
    </Modal>
  );
}

function ReviewModal({ id, changes, onClose, onPublished }: { id: string; changes: string[]; onClose: () => void; onPublished: (updated: number) => void }) {
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function publish() { setBusy(true); setErr(null); const { ok, j } = await post("/api/outbound/saved", { action: "publish_draft", id }); setBusy(false); if (!ok) return setErr(j.error); onPublished(j.updated ?? 0); }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Save recipe</h2>
      <ul className="ag-changes small">{changes.map((c, n) => <li key={n}>{c}</li>)}</ul>
      <span className="tiny dim">Tables that call it use the new version on their next run; values already found stay.</span>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Keep editing</button><button className="btn primary" disabled={busy} onClick={publish}>{busy ? "Publishing…" : "Publish"}</button></div>
    </Modal>
  );
}
