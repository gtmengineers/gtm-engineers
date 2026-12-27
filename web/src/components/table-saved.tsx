"use client";
// Saved AI and saved steps: the Saved page (list, four starters, editor with "draft from a description"), and the
// Saved tab in Add column (map the inputs, add the column, run some rows).
import { useEffect, useState } from "react";
import Link from "next/link";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { post } from "@/components/outbound-agent";
import { ColumnPick } from "@/components/outbound-columns";
import { cents } from "@/lib/money";

type Out = { name: string; type: "text" | "number" | "yesno" };
type Doc = { name: string; text?: string; chars?: number };
export type Mcp = { url: string; name: string; header_name?: string; header_value?: string; has_header?: boolean; tools?: string[]; call?: { tool: string; args: Record<string, string> } };
export type Tools = { table?: { table_id: string; there: string; by: string }; crm?: boolean; salesforce?: boolean; url?: boolean; navigator?: boolean; mcp?: Mcp };
export type Saved = { id: string; kind: "ai" | "step"; name: string; prompt?: string; outputs: Out[]; web: boolean; inputs: string[]; spec?: any; version: number; updated_at: string; created_at?: string; used_in: { table_id: string; table: string; column: string }[]; created_by?: string | null; status?: "draft" | "live"; deleted_at?: string | null; docs?: Doc[]; tools?: Tools;
  meta?: { description?: string; tags?: string[]; starred?: boolean; inputs?: Record<string, { label: string; required: boolean }> }; editing?: boolean; cost?: { credits: number; usage: boolean }; opened_by_me?: string | null };
/** The tools an agent uses, by name (for lists). */
export const toolNames = (i: { web?: boolean; tools?: Tools }) => [i.tools?.url && "Retrieve URL", i.web && "Web search", i.tools?.crm && "HubSpot", i.tools?.salesforce && "Salesforce", i.tools?.table && "Table", i.tools?.navigator && "Web Navigator", i.tools?.mcp && i.tools.mcp.name].filter(Boolean) as string[];
/** What each kind of column is, as a short tag (Save as recipe, the recipe's steps). */
export const STEP_TAG: Record<string, string> = { input: "manual", ai: "AI", research: "web", enrichment: "data", waterfall: "waterfall", formula: "formula", code: "code", judge: "AI check", link: "look-up", lookup: "look-up", action: "sends", wait: "wait", step: "recipe", api: "API", branch: "branch" };
type Starter = { name: string; prompt: string; outputs: Out[]; web: boolean; inputs: string[] };
const TYPE_LABEL = { text: "Text", number: "Number", yesno: "Yes / no" };
const IN = /\{\{\s*([A-Za-z0-9_]+)(?:\.[A-Za-z0-9_]+)*\s*\}\}/g;
const inputsOf = (p: string) => [...new Set([...String(p ?? "").matchAll(IN)].map((m) => m[1]))];

export function useSaved(key = 0) {
  const [d, setD] = useState<{ items: Saved[]; starters: Starter[]; connections?: { hubspot: boolean; salesforce: boolean }; page_credits?: number } | null>(null);
  useEffect(() => { fetch("/api/outbound/saved", { cache: "no-store" }).then((r) => r.json()).then(setD).catch(() => {}); }, [key]);
  return d;
}

/** Edit a saved AI (or start one from a starter or a description). Saving changes every column that uses it. */
export function SavedEditor({ start, onClose, onSaved }: { start: Partial<Saved> | Starter | null; onClose: () => void; onSaved: () => void }) {
  const s = start as Partial<Saved> | null;
  const [name, setName] = useState(s?.name ?? ""); const [prompt, setPrompt] = useState(s?.prompt ?? "");
  const [outs, setOuts] = useState<Out[]>(s?.outputs?.length ? s.outputs : [{ name: "answer", type: "text" }]);
  const [web, setWeb] = useState(!!s?.web);
  const [words, setWords] = useState(""); const [drafting, setDrafting] = useState(false);
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  const inputs = inputsOf(prompt);
  // Documents it reads, look-ups it makes, and a test on values you type.
  const [docs, setDocs] = useState<Doc[]>(s?.docs ?? []); const [docsLoaded, setDocsLoaded] = useState(!s?.id);
  useEffect(() => { if (!s?.id || !(s.docs ?? []).length) { setDocsLoaded(true); return; } post("/api/outbound/saved", { action: "docs", id: s.id }).then(({ ok, j }) => { if (ok) setDocs(j.docs); setDocsLoaded(true); }); }, [s?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const [newDoc, setNewDoc] = useState<Doc | null>(null);
  const [tools, setTools] = useState<Tools>(s?.tools ?? {});
  const [tables, setTables] = useState<{ id: string; name: string }[]>([]); const [cols, setCols] = useState<{ value: string; label: string }[]>([]);
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables((j.own ?? []).map((t: any) => ({ id: t.id, name: t.name })))).catch(() => {}); }, []);
  useEffect(() => { const id = tools.table?.table_id; if (!id) { setCols([]); return; } fetch(`/api/outbound/columns?table_id=${id}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setCols((j.options ?? []).filter((o: any) => !o.value.includes(".")))).catch(() => setCols([])); }, [tools.table?.table_id]);
  const [vals, setVals] = useState<Record<string, string>>({}); const [tried, setTried] = useState<{ status: string; display: string; data: any; error: string | null } | null>(null); const [testing, setTesting] = useState(false);
  async function test() {
    setTesting(true); setErr(null); setTried(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "test_ai", prompt, outputs: outs, web, docs, tools, values: vals });
    setTesting(false); if (!ok) return setErr(j.error); setTried(j);
  }
  function readFile(f: File | undefined) {
    if (!f) return; if (f.size > 400_000) return setErr("That file is too big: paste the part that matters");
    const r = new FileReader(); r.onload = () => setNewDoc({ name: f.name.replace(/\.[a-z0-9]+$/i, ""), text: String(r.result ?? "") }); r.readAsText(f);
  }
  async function draft() {
    setDrafting(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "draft", words });
    setDrafting(false); if (!ok) return setErr(j.error);
    setName(j.name ?? name); setPrompt(j.prompt ?? prompt); if (j.outputs?.length) setOuts(j.outputs); setWeb(!!j.web);
  }
  async function save() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "save_ai", id: s?.id, name, prompt, outputs: outs, web, ...(docsLoaded ? { docs } : {}), tools });
    setBusy(false); if (!ok) return setErr(j.error); onSaved();
  }
  async function remove() {
    if (!s?.id) return; setBusy(true);
    const { ok, j } = await post("/api/outbound/saved", { action: "delete", id: s.id });
    setBusy(false); if (!ok) return setErr(j.error); onSaved();
  }
  return (
    <Modal wide onClose={onClose}>
      <div className="spread"><h2 style={{ margin: 0 }}>{s?.id ? "Edit agent" : "New agent"}</h2>{s?.id && <span className="tag mute">v{(s as Saved).version}</span>}</div>
      <div className="tb-sedit">
        <div className="col" style={{ gap: 14, minWidth: 0 }}>
          <label className="col small" style={{ gap: 4 }}><b>Name</b><input className="input" value={name} placeholder="Name" onChange={(e) => setName(e.target.value)} /></label>
          <label className="col small" style={{ gap: 4 }}><b>What it does</b>
            <textarea className="input" rows={6} value={prompt} placeholder="Write what it should do. Put the row values it reads in double braces, like {{company}}." onChange={(e) => setPrompt(e.target.value)} />
            <span className="tiny dim">{inputs.length ? <>Reads: {inputs.map((i) => <span key={i} className="tag mute" style={{ marginRight: 4 }}>{i}</span>)} · each one is matched to a column when you use it</> : "Put the row values it reads in double braces, like {{company}}."}</span></label>
          <div className="col small" style={{ gap: 6 }}><b>Outputs</b>
            {outs.map((o, i) => <div key={i} className="row" style={{ gap: 6, flexWrap: "nowrap" }}>
              <input className="input" style={{ flex: 1 }} aria-label="Output name" value={o.name} onChange={(e) => setOuts(outs.map((x, k) => (k === i ? { ...x, name: e.target.value } : x)))} />
              <select className="input ob-select" style={{ width: 130 }} aria-label="Output type" value={o.type} onChange={(e) => setOuts(outs.map((x, k) => (k === i ? { ...x, type: e.target.value as Out["type"] } : x)))}>{Object.entries(TYPE_LABEL).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
              <button className="btn ghost small" aria-label="Remove output" disabled={outs.length < 2} onClick={() => setOuts(outs.filter((_, k) => k !== i))}><Icon name="x" size={13} /></button></div>)}
            {outs.length < 8 && <button className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setOuts([...outs, { name: "", type: "text" }])}>+ Add an output</button>}
          </div>
          <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={web} onChange={(e) => setWeb(e.target.checked)} /><span><b>Search the web</b> <span className="dim">· looks each row up on Google and reads pages; answers come with sources</span></span></label>
          <div className="col small" style={{ gap: 6 }}><b>Documents it reads <span className="dim" style={{ fontWeight: 400 }}>{docs.length ? `· ${docs.length}` : ""}</span></b>
            {docs.map((d, i) => <div key={i} className="row tb-doc" style={{ gap: 6, flexWrap: "nowrap" }}><Icon name="file" size={13} /><span className="grow ob-ellip">{d.name}</span><span className="tiny dim">{(d.text?.length ?? d.chars ?? 0).toLocaleString("en-US")} characters</span><button className="btn ghost small" aria-label={`Remove ${d.name}`} onClick={() => setDocs(docs.filter((_, k) => k !== i))}><Icon name="x" size={12} /></button></div>)}
            {newDoc ? <div className="col" style={{ gap: 6 }}>
              <input className="input" placeholder="Document name" value={newDoc.name} onChange={(e) => setNewDoc({ ...newDoc, name: e.target.value })} />
              <textarea className="input" rows={4} placeholder="Paste the text: a case study, pricing, your pitch" value={newDoc.text ?? ""} onChange={(e) => setNewDoc({ ...newDoc, text: e.target.value })} />
              <div className="row" style={{ gap: 6 }}><label className="btn small ghost">Upload a text file<input type="file" accept=".txt,.md,.csv,.json,.html" hidden onChange={(e) => readFile(e.target.files?.[0])} /></label><span className="grow" />
                <button className="btn small ghost" onClick={() => setNewDoc(null)}>Cancel</button><button className="btn small" disabled={!newDoc.text?.trim()} onClick={() => { setDocs([...docs, { name: newDoc.name.trim() || "Document", text: newDoc.text }]); setNewDoc(null); }}>Add document</button></div>
            </div> : docs.length < 10 && <button className="linkbtn small" style={{ alignSelf: "flex-start" }} disabled={!docsLoaded} onClick={() => setNewDoc({ name: "", text: "" })}>+ Add a document</button>}
          </div>
          <div className="col small" style={{ gap: 6 }}><b>Look-ups before it answers</b>
            <label className="row" style={{ gap: 8 }}><input type="checkbox" checked={!!tools.table} onChange={(e) => setTools({ ...tools, table: e.target.checked ? { table_id: tables[0]?.id ?? "", there: "", by: inputs[0] ?? "" } : undefined })} /><span>Matching rows from one of your tables</span></label>
            {tools.table && <div className="row" style={{ gap: 6, paddingLeft: 24 }}>
              <select className="input ob-select" style={{ width: "auto", maxWidth: 200 }} aria-label="Table" value={tools.table.table_id} onChange={(e) => setTools({ ...tools, table: { ...tools.table!, table_id: e.target.value, there: "" } })}><option value="">Pick a table</option>{tables.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select>
              <span className="dim">where</span>
              <select className="input ob-select" style={{ width: "auto", maxWidth: 160 }} aria-label="Column there" value={tools.table.there} onChange={(e) => setTools({ ...tools, table: { ...tools.table!, there: e.target.value } })}><option value="">a column</option>{cols.map((c) => <option key={c.value} value={c.value}>{c.label}</option>)}</select>
              <span className="dim">is</span>
              <select className="input ob-select" style={{ width: "auto", maxWidth: 140 }} aria-label="Matches" value={tools.table.by} onChange={(e) => setTools({ ...tools, table: { ...tools.table!, by: e.target.value } })}><option value="">a value it reads</option>{inputs.map((x) => <option key={x} value={x}>{x}</option>)}</select>
            </div>}
            <label className="row" style={{ gap: 8 }}><input type="checkbox" checked={!!tools.crm} onChange={(e) => setTools({ ...tools, crm: e.target.checked || undefined })} /><span>The person in your CRM (HubSpot), by their email</span></label>
          </div>
          <div className="col small tb-stest" style={{ gap: 6 }}><b>Test it</b>
            {inputs.length ? inputs.map((x) => <label key={x} className="ob-map small"><span>{x.replace(/_/g, " ")}</span><input className="input" style={{ flex: 1, minWidth: 220 }} placeholder={`A ${x.replace(/_/g, " ")}`} value={vals[x] ?? ""} onChange={(e) => setVals({ ...vals, [x]: e.target.value })} /></label>) : <span className="tiny dim">It reads no row values; Test runs it as is.</span>}
            <button className="btn small" style={{ alignSelf: "flex-start" }} disabled={testing || !prompt.trim() || inputs.some((x) => !vals[x]?.trim())} onClick={test}>{testing ? "Testing…" : "Test"}</button>
            {tried && <div className={`tb-tested ${tried.status === "done" ? "" : "bad"}`}>{tried.status === "done" ? (tried.data && typeof tried.data === "object" && !Array.isArray(tried.data) ? Object.entries(tried.data).filter(([k]) => !k.startsWith("_")).map(([k, v]) => <div key={k}><span className="dim">{k}:</span> {String(v)}</div>) : tried.display) : tried.error ?? tried.display}</div>}
          </div>
          {s?.id && (s as Saved).used_in?.length > 0 && <div className="small"><b>Used in</b> <span className="dim">· saving changes all of them</span>{(s as Saved).used_in.map((u, i) => <div key={i}><Link href={`/outbound/t/${u.table_id}`}>{u.table}</Link> <span className="dim">› {u.column}</span></div>)}</div>}
        </div>
        <aside className="tb-sdraft"><b className="small"><Icon name="wand" size={13} /> Draft from a description</b><span className="tiny dim">Your Claude drafts the name, what it does and the outputs. Nothing is saved until you save.</span>
          <textarea className="input" rows={4} value={words} placeholder="Describe it in a sentence" onChange={(e) => setWords(e.target.value)} />
          <button className="btn small" disabled={!words.trim() || drafting} onClick={draft}>{drafting ? "Drafting…" : "Draft it"}</button></aside>
      </div>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end" }}>
        {s?.id && <button className="btn danger" style={{ marginRight: "auto" }} disabled={busy} onClick={remove}>Delete</button>}
        <button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !name.trim() || !prompt.trim()} onClick={save}>{busy ? "Saving…" : s?.id ? "Save changes" : "Save"}</button>
      </div>
    </Modal>
  );
}

/** The Saved page: saved AI and saved steps, the four starters, where each is used. */
export function SavedPage() {
  const [k, setK] = useState(0); const d = useSaved(k);
  const [tab, setTab] = useState<"ai" | "step" | "trash">("ai");
  const [edit, setEdit] = useState<Partial<Saved> | Starter | null | undefined>(undefined);
  const [find, setFind] = useState(""); const [by, setBy] = useState("");
  const owners = [...new Set((d?.items ?? []).map((i) => i.created_by).filter(Boolean) as string[])];
  const items = (d?.items ?? []).filter((i) => (tab === "trash" ? !!i.deleted_at : i.kind === tab && !i.deleted_at) && (!by || i.created_by === by) && (!find.trim() || `${i.name} ${i.prompt ?? ""}`.toLowerCase().includes(find.trim().toLowerCase())));
  async function act(action: string, id: string, extra: Record<string, any> = {}) { const { ok, j } = await post("/api/outbound/saved", { action, id, ...extra }); if (!ok) alert(j.error); setK((x) => x + 1); }
  return (
    <div className="tb-savedpage">
      <div className="spread"><div><h1>Saved</h1><div className="sub">AI you write once and use in any table · steps you save from a table</div></div>{tab === "ai" && <button className="btn primary" onClick={() => setEdit(null)}><Icon name="plus" size={14} />New saved AI</button>}</div>
      <div className="tb-ptabs" style={{ margin: "8px 0 0", justifyContent: "flex-start", gap: 16, padding: 0 }} role="tablist">{([["ai", "AI"], ["step", "Steps"], ["trash", "Trash"]] as const).map(([t, l]) => <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "on" : ""} onClick={() => setTab(t)}>{l} <span className="dim">{(d?.items ?? []).filter((i) => i.kind === t).length}</span></button>)}</div>
      <div className="row" style={{ gap: 8, margin: "4px 0" }}>
        <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search saved" placeholder="Search" value={find} onChange={(e) => setFind(e.target.value)} /></span>
        {owners.length > 1 && <select className="input ob-select" style={{ width: "auto" }} aria-label="Made by" value={by} onChange={(e) => setBy(e.target.value)}><option value="">Anyone</option>{owners.map((o) => <option key={o} value={o}>{o}</option>)}</select>}
      </div>
      {tab === "ai" && <div className="tb-starters">{(d?.starters ?? []).map((s) => <button key={s.name} className="tb-starter" onClick={() => setEdit(s)}><b>{s.name}</b><span className="tiny dim">{s.prompt.replace(IN, "$1").slice(0, 90)}…</span><span className="tiny">{s.web ? "Searches the web · " : ""}{s.outputs.map((o) => o.name).join(", ")}</span></button>)}</div>}
      {!d ? <div className="small dim">Loading…</div> : !items.length ? <div className="tb-empty small dim">{tab === "ai" ? "Nothing saved yet. Start from one above, write your own, or save an AI column from its menu (Save as reusable AI)." : "No steps yet. In a table, open a column's menu and pick Save as step: its columns are saved together and can be added to any table."}</div> : (
        <table className="tb-list"><thead><tr><th>Name</th><th>{tab === "ai" ? "What it does" : tab === "step" ? "Columns" : "What it was"}</th><th>Reads</th><th>Used in</th><th>By</th><th>Updated</th><th /></tr></thead>
          <tbody>{items.map((i) => <tr key={i.id} onClick={() => tab !== "trash" && i.kind === "ai" && setEdit(i)} style={{ cursor: tab !== "trash" && i.kind === "ai" ? "pointer" : "default" }}>
            <td><b>{i.name}</b>{i.web && <span className="tag mute" style={{ marginLeft: 6 }}>Web</span>}{i.status === "draft" && <span className="tag warn" style={{ marginLeft: 6 }}>Draft</span>}{(i.docs?.length ?? 0) > 0 && <span className="tag mute" style={{ marginLeft: 6 }} title={(i.docs ?? []).map((x) => x.name).join(", ")}>{i.docs!.length} {i.docs!.length === 1 ? "doc" : "docs"}</span>}</td>
            <td className="dim">{i.kind === "ai" ? String(i.prompt).slice(0, 90) : (i.spec?.columns ?? []).map((c: any) => c.name).join(" → ")}</td>
            <td>{i.inputs.map((x) => <span key={x} className="tag mute" style={{ marginRight: 4 }}>{x}</span>)}</td>
            <td>{i.used_in.length ? `${i.used_in.length} ${i.used_in.length === 1 ? "column" : "columns"}` : <span className="dim">Not used</span>}</td>
            <td className="dim">{i.created_by ?? ""}</td>
            <td className="dim">{new Date(i.updated_at).toLocaleDateString("en-US", { day: "numeric", month: "short" })}</td>
            <td style={{ textAlign: "right", whiteSpace: "nowrap" }} onClick={(e) => e.stopPropagation()}>{tab === "trash" ? <><button className="btn small" onClick={() => act("restore", i.id)}>Restore</button> <button className="btn small danger" onClick={() => act("purge", i.id)}>Delete now</button></>
              : <>{i.kind === "step" && <button className="btn small" title={i.status === "draft" ? "Show it in every table's Add column › Saved" : "Hide it from tables while you change it"} onClick={() => act("publish", i.id, { live: i.status === "draft" })}>{i.status === "draft" ? "Publish" : "Back to draft"}</button>} <button className="btn ghost small" disabled={i.used_in.length > 0} title={i.used_in.length ? "Used in columns: detach them first" : "Move to the trash"} onClick={() => act("delete", i.id)}>Delete</button></>}</td></tr>)}</tbody></table>)}
      {edit !== undefined && <SavedEditor start={edit} onClose={() => setEdit(undefined)} onSaved={() => { setEdit(undefined); setK((x) => x + 1); }} />}
    </div>
  );
}

/** Add column › Saved: pick a saved AI, step or starter; map what it reads; add it. */
export function SavedTab({ tableId, options, sample, onAdded }: { tableId: string; options: { value: string; label: string }[]; sample: Record<string, string>; onAdded: (msg: string) => void }) {
  const [k, setK] = useState(0); const d = useSaved(k);
  const [pick, setPick] = useState<Saved | null>(null);
  const [map, setMap] = useState<Record<string, string>>({});
  // Each input: From column or Fixed value (the same text on every row).
  const [src, setSrc] = useState<Record<string, "col" | "fixed">>({}); const [fixed, setFixed] = useState<Record<string, string>>({});
  const [name, setName] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const [edit, setEdit] = useState<Starter | null>(null);
  const chosenInputs = () => ({ inputs: Object.fromEntries(Object.entries(map).filter(([k, v]) => v && src[k] !== "fixed")), fixed: Object.fromEntries(Object.entries(fixed).filter(([k, v]) => v.trim() && src[k] === "fixed")) });
  const [asOne, setAsOne] = useState(false); const [outs, setOuts] = useState<string[]>([]);
  const [tried, setTried] = useState<{ steps: { name: string; status: string; display: string }[]; credits: number } | null>(null); const [testing, setTesting] = useState(false);
  async function testStep() {
    if (!pick) return; setTesting(true); setErr(null); setTried(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "test_step", table_id: tableId, id: pick.id, ...chosenInputs() });
    setTesting(false); if (!ok) return setErr(j.error); setTried(j);
  }
  const guess = (n: string) => options.find((o) => o.value === n)?.value ?? options.find((o) => o.value.replace(/_name$/, "") === n || o.label.toLowerCase() === n.replace(/_/g, " "))?.value ?? "";
  function choose(s: Saved) { setPick(s); setName(""); setErr(null); setTried(null); setAsOne(false); setSrc({}); setFixed({}); setOuts(s.spec?.outputs?.length ? s.spec.outputs : (s.spec?.columns ?? []).slice(-1).map((c: any) => c.key)); const keys = s.kind === "ai" ? s.inputs : (s.spec?.inputs ?? []).map((i: any) => i.key); setMap(Object.fromEntries(keys.map((x: string) => [x, guess(x)]))); }
  async function add(run: "none" | "first10" | "all") {
    if (!pick) return; setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", pick.kind === "ai" ? { action: "use_ai", table_id: tableId, id: pick.id, ...chosenInputs(), name, run } : { action: "use_step", table_id: tableId, id: pick.id, ...chosenInputs(), run, ...(asOne ? { as_one: true, outputs: outs, name } : {}) });
    setBusy(false); if (!ok) return setErr(j.error);
    onAdded(pick.kind === "ai" ? `${j.name} added${j.ran ? `, running ${j.ran} rows` : ""}.` : `${j.added.length} ${j.added.length === 1 ? "column" : "columns"} added${j.ran ? `, running ${j.ran} rows` : ""}.`); setPick(null);
  }
  if (!d) return <div className="small dim">Loading…</div>;
  if (pick) {
    const keys: { key: string; label: string; required: boolean }[] = pick.kind === "ai" ? pick.inputs.map((x) => ({ key: x, label: pick.meta?.inputs?.[x]?.label || x.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase()), required: pick.meta?.inputs?.[x]?.required !== false })) : (pick.spec?.inputs ?? []).map((i: any) => ({ key: i.key, label: i.name, required: i.required !== false }));
    const missing = keys.some((x) => x.required && (src[x.key] === "fixed" ? !fixed[x.key]?.trim() : !map[x.key]));
    const needs = keys.filter((x) => x.required && (src[x.key] === "fixed" ? !fixed[x.key]?.trim() : !map[x.key])).map((x) => x.label);
    return <div className="col" style={{ gap: 12 }}>
      <button className="linkbtn small" style={{ alignSelf: "flex-start" }} onClick={() => setPick(null)}>← Recipes</button>
      <div><b>{pick.name}</b>{pick.web && <span className="tag mute" style={{ marginLeft: 6 }}>Web</span>}<div className="tiny dim">{pick.kind === "ai" ? `Outputs: ${pick.outputs.map((o) => o.name).join(", ")} · edits to it change every column that uses it` : `Adds ${(pick.spec?.columns ?? []).map((c: any) => c.name).join(", ")}`}</div></div>
      {keys.length > 0 && <div className="col" style={{ gap: 8 }}><b className="small">Inputs</b>{keys.map((x) => <div key={x.key} className="ag-inrow small">
        <span>{x.label}{x.required ? <span className="dim"> · required</span> : <span className="dim"> · optional</span>}</span>
        <div className="row" style={{ gap: 6, flexWrap: "nowrap", minWidth: 0 }}>
          <select className="input ob-select ag-srcsel" aria-label={`${x.label}: where it comes from`} value={src[x.key] ?? "col"} onChange={(e) => setSrc({ ...src, [x.key]: e.target.value as "col" | "fixed" })}><option value="col">From column</option><option value="fixed">Fixed value</option></select>
          <div style={{ flex: 1, minWidth: 0 }}>{src[x.key] === "fixed" ? <input className="input" style={{ width: "100%" }} aria-label={`${x.label}: fixed value`} placeholder={x.required ? "Required" : "Optional"} value={fixed[x.key] ?? ""} onChange={(e) => setFixed({ ...fixed, [x.key]: e.target.value })} />
            : <ColumnPick label={x.label} options={options} value={map[x.key] ?? ""} sample={sample} onChange={(v) => setMap({ ...map, [x.key]: v })} />}</div></div></div>)}</div>}
      {pick.kind === "step" && <div className="col small" style={{ gap: 6 }}>
        <label className="row" style={{ gap: 8 }}><input type="checkbox" checked={asOne} onChange={(e) => setAsOne(e.target.checked)} /><span><b>Add as one column</b> <span className="dim">· its steps run inside one cell</span></span></label>
        {asOne && <div className="col" style={{ gap: 4, paddingLeft: 24 }}><span className="dim" title="Only these values reach this table. The other steps still run inside the recipe.">Send back ({outs.length} of {(pick.spec?.columns ?? []).length})</span>{(pick.spec?.columns ?? []).map((c: any) => <label key={c.key} className="row" style={{ gap: 6 }}><input type="checkbox" checked={outs.includes(c.key)} onChange={(e) => setOuts(e.target.checked ? [...outs, c.key] : outs.filter((x) => x !== c.key))} />{c.name}</label>)}</div>}
        <div className="row" style={{ gap: 6 }}><button className="btn small" disabled={testing || missing} onClick={testStep}>{testing ? "Testing…" : "Test on row 1"}</button><span className="tiny dim">Nothing is saved or sent</span></div>
        {tried && <div className="tb-tested">{tried.steps.map((x, i) => <div key={i}><span className="dim">{x.name}:</span> {x.display}</div>)}{tried.credits ? <div className="tiny dim">{cents(tried.credits)}</div> : null}</div>}
      </div>}
      {(pick.kind === "ai" || asOne) && <label className="col small" style={{ gap: 4 }}><b>Column name</b><input className="input" placeholder={pick.name} value={name} onChange={(e) => setName(e.target.value)} /></label>}
      {missing && <div className="tb-missing"><Icon name="info" size={14} />Map required input: {needs.join(", ")}.</div>}
      {err && <div className="pl-act err">{err}</div>}
      <div className="row" style={{ gap: 6 }}><button className="btn primary" disabled={busy || missing} onClick={() => add("all")}>{busy ? "Adding…" : "Add and run all rows"}</button><button className="btn" disabled={busy || missing} onClick={() => add("first10")}>Run 10 rows</button><button className="btn ghost" disabled={busy || missing} onClick={() => add("none")}>Add without running</button></div>
    </div>;
  }
  const live = d.items.filter((i) => !i.deleted_at && i.status !== "draft");
  const ai = live.filter((i) => i.kind === "ai"), steps = live.filter((i) => i.kind === "step");
  const row = (s: Saved) => <button key={s.id} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => choose(s)}><span className={`ob-pi ${s.kind === "ai" ? "t-ai" : "t-n"}`}><Icon name={s.kind === "ai" ? "sparkles" : "layers"} size={15} /></span><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{s.name}</span><span className="tiny dim ob-ellip">{s.kind === "ai" ? `${s.web ? "Searches the web · " : ""}${s.outputs.map((o) => o.name).join(", ")}` : `${(s.spec?.columns ?? []).length} columns`} · used in {s.used_in.length}</span></span>{s.web || s.kind === "step" ? null : <span className="tb-free" title="Runs on your own Claude or ChatGPT">Free</span>}</button>;
  return <>
    <div className="tb-sec"><span>Agents</span><Link className="tiny" href="/outbound/agents">Manage</Link></div>
    {ai.length ? ai.map(row) : <span className="tiny dim">None yet. Start from one below, or save an AI column from its menu.</span>}
    <div className="tb-sec"><span>Starters</span></div>
    {d.starters.map((s) => <button key={s.name} type="button" className="ob-pick ob-pick2 tb-item" onClick={() => setEdit(s)}><span className="ob-pi t-ai"><Icon name="wand" size={15} /></span><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{s.name}</span><span className="tiny dim ob-ellip">{s.web ? "Searches the web · " : ""}{s.outputs.map((o) => o.name).join(", ")} · edit, save, then use</span></span></button>)}
    <div className="tb-sec"><span>Recipes</span><Link className="tiny" href="/outbound/recipes">Manage</Link></div>
    {steps.length ? steps.map(row) : <span className="tiny dim">None yet. Open a column&apos;s menu and pick Save as recipe.</span>}
    {edit && <SavedEditor start={edit} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); setK((x) => x + 1); }} />}
  </>;
}

/** Save as recipe: name, description, the steps with their type, and what is sent back to the table that calls it.
 *  For the column menu in a table. */
export function SaveRecipeDialog({ tableId, col, cols, onClose, onDone }: { tableId: string; col: { key: string; name: string }; cols: { key: string; name: string; kind: string; depends_on: string[] }[]; onClose: () => void; onDone: (msg: string) => void }) {
  const need = (k: string, out = new Set<string>()): Set<string> => { const c = cols.find((x) => x.key === k); if (!c || c.kind === "input" || out.has(k)) return out; out.add(k); c.depends_on.forEach((d) => need(d, out)); return out; };
  const [keys, setKeys] = useState<string[]>(() => [...need(col.key)]);
  const [back, setBack] = useState<string[]>([col.key]);
  const [name, setName] = useState(col.name); const [description, setDescription] = useState("");
  const [err, setErr] = useState<string | null>(null); const [busy, setBusy] = useState(false);
  // Everything the picked steps need comes along (a step can't run without the ones it reads).
  const all = new Set<string>(); keys.forEach((k) => need(k, all));
  const steps = cols.filter((c) => all.has(c.key));
  const reads = [...new Set(steps.flatMap((c) => c.depends_on).filter((d) => !all.has(d)))];
  const sent = back.filter((k) => all.has(k));
  async function go() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "save_step", table_id: tableId, keys: [...all], name, description, outputs: sent });
    setBusy(false); if (!ok) return setErr(j.error);
    onDone(`Saved "${j.name}". It takes ${j.inputs} ${j.inputs === 1 ? "input" : "inputs"}. Add it from Add column › Recipes.`);
  }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Save as recipe</h2>
      <span className="small dim" title="Columns your selection uses but does not include become the recipe's inputs, supplied per row by whoever calls it.">Any table can then run these steps as a single column.</span>
      <label className="col small" style={{ gap: 4 }}><b>Name</b><input className="input" autoFocus value={name} onChange={(e) => setName(e.target.value)} /></label>
      <label className="col small" style={{ gap: 4 }}><b>Description (optional)</b><textarea className="input" rows={2} placeholder="What it takes in, what it gives back." value={description} onChange={(e) => setDescription(e.target.value)} /></label>
      <div className="col small" style={{ gap: 4 }}><div className="spread"><b>Steps</b><span className="tiny dim">{all.size} selected</span></div>
        <div className="ag-steplist">{cols.map((c) => { const isIn = c.kind === "input"; const on = all.has(c.key); const forced = on && !keys.includes(c.key); return (
          <label key={c.key} className={`ag-stepline ${isIn ? "dim" : ""}`} title={isIn ? (reads.includes(c.key) ? "Becomes an input" : "Typed or imported: becomes an input when a step reads it") : forced ? "Needed by a step you picked" : undefined}>
            <input type="checkbox" disabled={isIn || forced} checked={on || (isIn && reads.includes(c.key))} onChange={(e) => setKeys(e.target.checked ? [...keys, c.key] : keys.filter((k) => k !== c.key))} />
            <span className="grow ob-ellip">{c.name}</span><span className="ag-tag">{STEP_TAG[c.kind] ?? c.kind}</span></label>); })}</div>
        {reads.length > 0 && <span className="tiny dim">Inputs: {reads.map((k) => cols.find((c) => c.key === k)?.name ?? k).join(", ")}</span>}
      </div>
      <div className="col small" style={{ gap: 4 }}><div className="spread"><b title="Only these values reach the calling table. Unchecked steps still run; their results stay inside the recipe.">Send back to the caller</b><span className="tiny dim">{sent.length} of {steps.length}</span></div>
        {steps.map((c) => <label key={c.key} className="ag-stepline"><input type="checkbox" checked={sent.includes(c.key)} onChange={(e) => setBack(e.target.checked ? [...back, c.key] : back.filter((k) => k !== c.key))} /><span className="grow ob-ellip">{c.name}</span></label>)}
      </div>
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || !all.size || !name.trim() || !sent.length} onClick={go}>{busy ? "Saving…" : "Save recipe"}</button></div>
    </Modal>
  );
}
