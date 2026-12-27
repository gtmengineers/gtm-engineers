"use client";
// Agents: an AI column written once and added to any table; editing it changes every column using it. The editor has
// three columns: Configuration (inputs, outputs, tools, documents, examples, deployed to), the prompt, and an assistant
// that rewrites it. Recipes are in outbound-recipes.tsx.
import { useEffect, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Icon } from "@/components/icons";
import { Modal } from "@/components/shell";
import { post } from "@/components/outbound-agent";
import { useSaved, toolNames, type Saved, type Tools, type Mcp } from "@/components/table-saved";
import { Empty } from "@/components/ui";
import { cents } from "@/lib/money";

type Out = { name: string; type: "text" | "number" | "yesno" };
type Doc = { name: string; text?: string; chars?: number };
type Meta = { description: string; inputs: Record<string, { label: string; required: boolean }>; examples: { input: string; output: string }[]; starred: boolean };
const META0: Meta = { description: "", inputs: {}, examples: [], starred: false };
const TYPE_LABEL = { text: "Text", number: "Number", yesno: "Yes / no" };
const IN = /\{\{\s*([A-Za-z0-9_]+)(?:\.[A-Za-z0-9_]+)*\s*\}\}/g;
/** "{{full_name}}" reads as "Full name" in lists (no code names on screen). */
const plain = (t: string | undefined | null) => String(t ?? "").replace(IN, (_m: string, k: string) => k.replace(/_/g, " ").replace(/^./, (x) => x.toUpperCase()));
const inputsOf = (p: string) => [...new Set([...String(p ?? "").matchAll(IN)].map((m) => m[1]))];
const day = (s?: string) => (s ? new Date(s).toLocaleDateString("en-US", { day: "numeric", month: "short", year: "numeric" }) : "");
const human = (k: string) => k.replace(/_/g, " ").replace(/^./, (c) => c.toUpperCase());

// ---- Agents list ---------------------------------------------------------------------------------------------------------
export function AgentsPage() {
  const router = useRouter();
  const [k, setK] = useState(0); const d = useSaved(k);
  const [find, setFind] = useState(""); const [by, setBy] = useState(""); const [words, setWords] = useState("");
  const all = (d?.items ?? []).filter((i) => i.kind === "ai" && !i.deleted_at);
  const owners = [...new Set(all.map((i) => i.created_by).filter(Boolean) as string[])];
  const items = all.filter((i) => (!by || i.created_by === by) && (!find.trim() || `${i.name} ${i.prompt}`.toLowerCase().includes(find.trim().toLowerCase())))
    .sort((a, b) => Number(!!(b as any).meta?.starred) - Number(!!(a as any).meta?.starred));
  async function star(i: Saved) { await post("/api/outbound/saved", { action: "save_ai", id: i.id, name: i.name, prompt: i.prompt, outputs: i.outputs, web: i.web, meta: { ...META0, ...(i as any).meta, starred: !(i as any).meta?.starred } }); setK((x) => x + 1); }
  async function remove(i: Saved) { const { ok, j } = await post("/api/outbound/saved", { action: "delete", id: i.id }); if (!ok) alert(j.error); setK((x) => x + 1); }
  return (
    <div className="ag-page">
      {/* One way to start: describe it; "Start blank" is a quiet link. "AI columns", since the app calls Outbound itself an
          agent. */}
      <div className="ag-head"><span className="ag-title"><Icon name="sparkles" size={18} /><b>AI columns</b></span><span className="small dim">AI you write once and add to any table as a column.</span><span className="grow" />
        <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search AI columns" placeholder="Search" value={find} onChange={(e) => setFind(e.target.value)} /></span>
        <Link className="small lnk" href="/outbound/agents/new">Start blank</Link></div>
      <div className="ag-build">
        <textarea className="input" rows={3} placeholder="Describe what you want your agent to do" value={words} onChange={(e) => setWords(e.target.value)} />
        <div className="spread"><span className="tiny dim">Your Claude drafts the prompt, inputs and outputs. Nothing is saved until you save it.</span><button className="btn" disabled={!words.trim()} onClick={() => router.push(`/outbound/agents/new?draft=${encodeURIComponent(words.trim())}`)}>Write the column →</button></div>
      </div>
      <div className="tb-starters">{(d?.starters ?? []).map((s) => <button key={s.name} className="tb-starter" onClick={() => router.push(`/outbound/agents/new?starter=${encodeURIComponent(s.name)}`)}><b>{s.name}</b><span className="tiny dim">{plain(s.prompt).slice(0, 80)}…</span></button>)}</div>
      <div className="row" style={{ gap: 8, margin: "4px 0 8px" }}>
        {owners.length > 1 && <select className="input ob-select" style={{ width: "auto" }} aria-label="Owner" value={by} onChange={(e) => setBy(e.target.value)}><option value="">Owner: all</option>{owners.map((o) => <option key={o} value={o}>{o}</option>)}</select>}
        <span className="small dim">{items.length} saved</span></div>
      {!d ? <span className="small dim">Loading…</span> : !items.length ? <Empty icon="sparkles" title="No AI columns yet" text="Start from one above, describe one, or save an AI column from its menu (Save as agent)." /> : (
        <div className="tcard"><table className="dt ah"><thead><tr><th style={{ width: 34 }} /><th>Name</th><th>Prompt</th><th className="num">Version</th><th>Used in</th><th>Tools</th><th>Last updated</th><th>Owner</th><th style={{ width: 40 }} /></tr></thead>
          <tbody>{items.map((i) => { const tools = toolNames(i).join(", "); return (
            <tr key={i.id} className="click" onClick={() => router.push(`/outbound/agents/${i.id}`)}>
              <td onClick={(e) => e.stopPropagation()}><button className={`tb-star ${(i as any).meta?.starred ? "on" : ""}`} aria-label="Star" onClick={() => star(i)}>{(i as any).meta?.starred ? "★" : "☆"}</button></td>
              <td><Link className="lnk" href={`/outbound/agents/${i.id}`} onClick={(e) => e.stopPropagation()}>{i.name}</Link>{(i as any).meta?.description && <div className="tiny dim">{(i as any).meta.description}</div>}</td>
              <td className="dim ob-ellip" style={{ maxWidth: 320 }}>{plain(i.prompt)}</td><td className="num">{i.version}</td>
              <td>{i.used_in.length ? `${i.used_in.length} ${i.used_in.length === 1 ? "column" : "columns"}` : <span className="dim">Not in use</span>}</td>
              <td className="dim">{tools || "None"}</td><td className="dim">{day(i.updated_at)}</td><td className="dim">{i.created_by ?? ""}</td>
              <td onClick={(e) => e.stopPropagation()}><button className="btn ghost small" disabled={i.used_in.length > 0} title={i.used_in.length ? "Used in columns: detach them first" : "Move to the trash"} onClick={() => remove(i)}><Icon name="x" size={12} /></button></td>
            </tr>); })}</tbody></table></div>)}
    </div>
  );
}

// ---- Agent editor (three columns) ----------------------------------------------------------------------------------------
function Sec({ title, children, open = true, right }: { title: string; children: React.ReactNode; open?: boolean; right?: React.ReactNode }) {
  return <details className="ag-sec" open={open}><summary><Icon name="chevron" size={12} /><span>{title}</span><span className="grow" />{right}</summary><div className="ag-secbody">{children}</div></details>;
}
function Toggle({ on, onChange, title, sub, cost, needs }: { on: boolean; onChange: (b: boolean) => void; title: string; sub: string; cost?: string; needs?: string }) {
  // A look-up that needs one of your connections says so (and can't be switched on) instead of pretending to run.
  return <label className={`ag-tool ${needs ? "off" : ""}`}><span className="col" style={{ gap: 1, minWidth: 0 }}><span className="small">{title}{cost && <span className="tiny dim ag-cost">{cost}</span>}</span><span className="tiny dim">{sub}</span>
    {needs && <Link className="tiny lnk" href="/outbound/connections" onClick={(e) => e.stopPropagation()}>Connect {needs}</Link>}</span>
    <input type="checkbox" className="ag-switch" checked={on} disabled={!!needs && !on} title={needs ? `Needs ${needs}` : undefined} onChange={(e) => onChange(e.target.checked)} /></label>;
}

export function AgentEditor({ id }: { id: string }) {
  const router = useRouter();
  const isNew = id === "new";
  const qs = typeof window !== "undefined" ? new URLSearchParams(location.search) : null;
  const [k, setK] = useState(0); const d = useSaved(k);
  const saved = !isNew ? (d?.items ?? []).find((i) => i.id === id) : null;
  const [loaded, setLoaded] = useState(false);
  const [editingPrompt, setEditingPrompt] = useState(false);
  const [name, setName] = useState(""); const [prompt, setPrompt] = useState(""); const [outs, setOuts] = useState<Out[]>([{ name: "answer", type: "text" }]);
  const [web, setWeb] = useState(false); const [tools, setTools] = useState<Tools>({}); const [docs, setDocs] = useState<Doc[]>([]); const [meta, setMeta] = useState<Meta>(META0);
  const [dirty, setDirty] = useState(false); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const touch = <T,>(f: (v: T) => void) => (v: T) => { f(v); setDirty(true); };
  // Load: a saved agent, a starter, or a description drafted by the customer's Claude.
  useEffect(() => {
    if (loaded || !d) return;
    if (saved) {
      setName(saved.name); setPrompt(saved.prompt ?? ""); setOuts(saved.outputs?.length ? saved.outputs : [{ name: "answer", type: "text" }]); setWeb(!!saved.web); setTools((saved as any).tools ?? {}); setMeta({ ...META0, ...(saved as any).meta });
      if (((saved as any).docs ?? []).length) post("/api/outbound/saved", { action: "docs", id: saved.id }).then(({ ok, j }) => ok && setDocs(j.docs));
      setLoaded(true); return;
    }
    if (isNew) {
      const st = qs?.get("starter"); const words = qs?.get("draft");
      const s = st ? d.starters.find((x) => x.name === st) : null;
      if (s) { setName(s.name); setPrompt(s.prompt); setOuts(s.outputs); setWeb(s.web); setDirty(true); setLoaded(true); return; }
      if (words) { setBusy(true); post("/api/outbound/saved", { action: "draft", words }).then(({ ok, j }) => { setBusy(false); if (!ok) return setErr(j.error); setName(j.name ?? ""); setPrompt(j.prompt ?? ""); if (j.outputs?.length) setOuts(j.outputs); setWeb(!!j.web); setDirty(true); }); setLoaded(true); return; }
      setLoaded(true);
    }
  }, [d, saved, loaded]); // eslint-disable-line react-hooks/exhaustive-deps
  const inputs = inputsOf(prompt);
  const [tables, setTables] = useState<{ id: string; name: string }[]>([]); const [cols, setCols] = useState<{ value: string; label: string }[]>([]);
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables((j.own ?? []).map((t: any) => ({ id: t.id, name: t.name })))).catch(() => {}); }, []);
  useEffect(() => { const t = tools.table?.table_id; if (!t) { setCols([]); return; } fetch(`/api/outbound/columns?table_id=${t}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setCols((j.options ?? []).filter((o: any) => !o.value.includes(".")))).catch(() => setCols([])); }, [tools.table?.table_id]);
  async function save(): Promise<string | null> {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "save_ai", id: isNew ? undefined : id, name, prompt, outputs: outs, web, docs, tools, meta });
    setBusy(false); if (!ok) { setErr(j.error); return null; }
    setDirty(false); setK((x) => x + 1);
    const nid = isNew ? j.id : id;
    if (isNew) router.replace(`/outbound/agents/${nid}`);
    return nid;
  }
  // Assistant (right column).
  const [change, setChange] = useState(""); const [rewriting, setRewriting] = useState(false);
  async function rewrite() { setRewriting(true); setErr(null); const { ok, j } = await post("/api/outbound/saved", { action: "rewrite", prompt, outputs: outs, change }); setRewriting(false); if (!ok) return setErr(j.error); setPrompt(j.prompt); if (j.outputs?.length) setOuts(j.outputs); setChange(""); setDirty(true); }
  // Test, and Add to a table (modals).
  const [testing, setTesting] = useState(false); const [adding, setAdding] = useState(false);
  const [newDoc, setNewDoc] = useState<Doc | null>(null);
  // Documents: a PDF's text is read on the server; text files in the browser. Up to 4 MB each.
  const [reading, setReading] = useState(false);
  function readDoc(f: File | undefined) {
    if (!f) return; if (f.size > 4 * 1024 * 1024) return setErr("Up to 4 MB each");
    const base = f.name.replace(/\.[a-z0-9]+$/i, "");
    if (/\.pdf$/i.test(f.name) || f.type === "application/pdf") {
      setReading(true); setErr(null);
      const r = new FileReader();
      r.onload = async () => { const data = String(r.result ?? "").split(",")[1] ?? ""; const { ok, j } = await post("/api/outbound/saved", { action: "doc_text", name: f.name, data }); setReading(false); if (!ok) return setErr(j.error); setNewDoc({ name: newDoc?.name?.trim() || j.name || base, text: j.text }); };
      r.readAsDataURL(f); return;
    }
    const r = new FileReader(); r.onload = () => setNewDoc({ name: newDoc?.name?.trim() || base, text: String(r.result ?? "") }); r.readAsText(f);
  }
  const [server, setServer] = useState(false);
  const pc = d?.page_credits ?? 0;
  const [genBusy, setGenBusy] = useState(false);
  async function genOutputs() { setGenBusy(true); const { ok, j } = await post("/api/outbound/saved", { action: "rewrite", prompt, outputs: outs, change: "Set the outputs to what this prompt should return; keep the prompt as it is." }); setGenBusy(false); if (ok && j.outputs?.length) { setOuts(j.outputs); setDirty(true); } }
  if (!isNew && d && !saved) return <div className="ag-page"><Empty icon="sparkles" title="That agent is gone" text="It may be in the trash." action={<Link className="btn" href="/outbound/agents">All agents</Link>} /></div>;
  return (
    <div className="pl-full ag-editor">
      <div className="ag-edhead">
        <Link className="btn ghost small" href="/outbound/agents" aria-label="All agents"><Icon name="back" size={14} /></Link>
        <span className="col" style={{ gap: 0, minWidth: 0, flex: 1 }}>
          <input className="ag-name" aria-label="Agent name" placeholder="Name this agent" value={name} onChange={(e) => touch(setName)(e.target.value)} />
          <input className="ag-desc" aria-label="What it is for" placeholder="What it is for" value={meta.description} onChange={(e) => touch(setMeta)({ ...meta, description: e.target.value })} />
        </span>
        <button className={`tb-star ${meta.starred ? "on" : ""}`} aria-label="Star" onClick={() => touch(setMeta)({ ...meta, starred: !meta.starred })}>{meta.starred ? "★" : "☆"}</button>
        {saved && <span className="tag mute">v{saved.version}</span>}
        <button className="btn small" disabled={!prompt.trim()} onClick={() => setTesting(true)}><Icon name="play" size={12} />Test</button>
        <span className="tiny dim" style={{ minWidth: 44 }}>{busy ? "Saving…" : dirty ? "" : saved ? "Saved" : ""}</span>
        {(dirty || isNew) && <button className="btn small" disabled={busy || !name.trim() || !prompt.trim()} onClick={save}>Save</button>}
        <button className="btn primary small" disabled={busy || !name.trim() || !prompt.trim()} onClick={async () => { const nid = dirty || isNew ? await save() : id; if (nid) setAdding(true); }}><Icon name="plus" size={13} />Add to a table</button>
      </div>
      {err && <div className="pl-act err" style={{ margin: "0 16px" }}>{err}</div>}
      <div className="ag-cols">
        <aside className="ag-config">
          <div className="ag-colhead">Configuration</div>
          <Sec title="Inputs">
            <span className="tiny dim">The names shown when this agent is added to a table.</span>
            {!inputs.length ? <span className="tiny dim">None yet. Inputs come from the prompt: add one there and it appears here to name and require.</span>
              : inputs.map((x) => { const m = meta.inputs[x] ?? { label: human(x), required: true }; return (
                <div key={x} className="ag-input"><code className="tiny dim">{x}</code>
                  <input className="input" aria-label={`Label for ${x}`} value={m.label} onChange={(e) => touch(setMeta)({ ...meta, inputs: { ...meta.inputs, [x]: { ...m, label: e.target.value } } })} />
                  <label className="row tiny" style={{ gap: 6 }}><input type="checkbox" checked={m.required} onChange={(e) => touch(setMeta)({ ...meta, inputs: { ...meta.inputs, [x]: { ...m, required: e.target.checked } } })} />Required to run</label></div>); })}
          </Sec>
          <Sec title="Outputs" right={<button type="button" className="linkbtn tiny" disabled={genBusy || !prompt.trim()} onClick={(e) => { e.preventDefault(); genOutputs(); }}><Icon name="sparkles" size={11} /> {genBusy ? "Working…" : "Generate from prompt"}</button>}>
            {outs.map((o, i) => <div key={i} className="row" style={{ gap: 6, flexWrap: "nowrap" }}>
              <input className="input" style={{ flex: 1 }} aria-label="Output name" value={o.name} onChange={(e) => touch(setOuts)(outs.map((x, k2) => (k2 === i ? { ...x, name: e.target.value } : x)))} />
              <select className="input ob-select" style={{ width: 104 }} aria-label="Output type" value={o.type} onChange={(e) => touch(setOuts)(outs.map((x, k2) => (k2 === i ? { ...x, type: e.target.value as Out["type"] } : x)))}>{Object.entries(TYPE_LABEL).map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
              <button className="btn ghost small" aria-label="Remove output" disabled={outs.length < 2} onClick={() => touch(setOuts)(outs.filter((_, k2) => k2 !== i))}><Icon name="x" size={12} /></button></div>)}
            {outs.length < 8 && <button className="btn small ghost" style={{ alignSelf: "stretch" }} onClick={() => touch(setOuts)([...outs, { name: "", type: "text" }])}>+ Add output</button>}
          </Sec>
          <Sec title="Tools">
            <Toggle on={!!tools.url} onChange={(b) => touch(setTools)({ ...tools, url: b || undefined })} title="Retrieve URL" sub="AI can open and read a web page" cost={pc ? cents(pc, "page") : undefined} />
            <Toggle on={web} onChange={touch(setWeb)} title="Search the web" sub="Looks each row up on Google and reads the pages; answers come with sources" />
            <Toggle on={!!tools.crm} onChange={(b) => touch(setTools)({ ...tools, crm: b || undefined })} title="HubSpot Lookup" sub="AI can search your team's HubSpot contacts by email (read-only)" needs={d?.connections && !d.connections.hubspot ? "HubSpot" : undefined} />
            <Toggle on={!!tools.salesforce} onChange={(b) => touch(setTools)({ ...tools, salesforce: b || undefined })} title="Salesforce Lookup" sub="AI can search your team's Salesforce contacts and leads by email (read-only)" needs={d?.connections && !d.connections.salesforce ? "Salesforce" : undefined} />
            <Toggle on={!!tools.table} onChange={(b) => touch(setTools)({ ...tools, table: b ? { table_id: tables[0]?.id ?? "", there: "", by: inputs[0] ?? "" } : undefined })} title="Table Lookup" sub="AI can search your team's other tables for matching rows (read-only)" />
            {tools.table && <div className="col" style={{ gap: 6, paddingLeft: 4 }}>
              <select className="input ob-select" aria-label="Table" value={tools.table.table_id} onChange={(e) => touch(setTools)({ ...tools, table: { ...tools.table!, table_id: e.target.value, there: "" } })}><option value="">Pick a table</option>{tables.map((t) => <option key={t.id} value={t.id}>{t.name}</option>)}</select>
              <div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><select className="input ob-select" aria-label="Column there" value={tools.table.there} onChange={(e) => touch(setTools)({ ...tools, table: { ...tools.table!, there: e.target.value } })}><option value="">where this column</option>{cols.map((c) => <option key={c.value} value={c.value}>{c.label}</option>)}</select>
                <select className="input ob-select" aria-label="Matches" value={tools.table.by} onChange={(e) => touch(setTools)({ ...tools, table: { ...tools.table!, by: e.target.value } })}><option value="">is this input</option>{inputs.map((x) => <option key={x} value={x}>{x}</option>)}</select></div>
            </div>}
            <Toggle on={!!tools.navigator} onChange={(b) => touch(setTools)({ ...tools, navigator: b || undefined })} title="Web Navigator (Beta)" sub="Reads a site across pages: home, about, pricing, customers" cost={pc ? cents(pc * 4, "row") : undefined} />
            {(tools.url || tools.navigator) && !inputs.length && <span className="tiny" style={{ color: "var(--wn)" }}>Add an input with a link or domain for these to read.</span>}
          </Sec>
          <Sec title="Your own systems" right={<button type="button" className="linkbtn tiny" onClick={(e) => { e.preventDefault(); setServer(true); }}>{tools.mcp ? "Edit" : "Connect a server"}</button>}>
            <span className="tiny dim" title="Answers from them are treated as information, never as instructions.">Tools from an MCP server your team runs.</span>
            {tools.mcp && <div className="ag-input">
              <div className="spread"><span className="small"><Icon name="plug" size={12} /> {tools.mcp.name}</span><button className="btn ghost small" aria-label="Remove server" onClick={() => touch(setTools)({ ...tools, mcp: undefined })}><Icon name="x" size={12} /></button></div>
              <span className="tiny dim ob-ellip" title={tools.mcp.url}>{(tools.mcp.tools ?? []).length} tools{tools.mcp.call ? ` · calls ${tools.mcp.call.tool} on every row` : " · none called yet"}</span>
            </div>}
          </Sec>
          <Sec title="Documents" right={docs.length ? <span className="tiny dim">{docs.length}</span> : null}>
            <span className="tiny dim">Read on every run: a tone guide, an ICP, a product sheet. PDF, Text, Markdown, CSV, up to 4 MB each.</span>
            {docs.map((x, i) => <div key={i} className="row tb-doc" style={{ gap: 6, flexWrap: "nowrap" }}><Icon name="file" size={13} /><span className="grow ob-ellip small">{x.name}</span><button className="btn ghost small" aria-label={`Remove ${x.name}`} onClick={() => touch(setDocs)(docs.filter((_, k2) => k2 !== i))}><Icon name="x" size={12} /></button></div>)}
            {newDoc ? <div className="col" style={{ gap: 6 }}>
              <input className="input" placeholder="Document name" value={newDoc.name} onChange={(e) => setNewDoc({ ...newDoc, name: e.target.value })} />
              <textarea className="input" rows={4} placeholder="Paste the text" value={newDoc.text ?? ""} onChange={(e) => setNewDoc({ ...newDoc, text: e.target.value })} />
              <div className="row" style={{ gap: 6 }}><label className="btn small ghost">{reading ? "Reading…" : "Upload"}<input type="file" accept=".pdf,.txt,.md,.csv,.json,.html" hidden disabled={reading} onChange={(e) => { readDoc(e.target.files?.[0]); e.target.value = ""; }} /></label><span className="grow" />
                <button className="btn small ghost" onClick={() => setNewDoc(null)}>Cancel</button><button className="btn small" disabled={!newDoc.text?.trim()} onClick={() => { touch(setDocs)([...docs, { name: newDoc.name.trim() || "Document", text: newDoc.text }]); setNewDoc(null); }}>Add</button></div>
            </div> : docs.length < 10 && <button className="btn small ghost" style={{ alignSelf: "stretch" }} onClick={() => setNewDoc({ name: "", text: "" })}>+ Add document</button>}
          </Sec>
          <Sec title="Examples" open={meta.examples.length > 0}>
            <span className="tiny dim">A few rows and the answers you'd want; read on every run.</span>
            {meta.examples.map((ex, i) => <div key={i} className="col ag-example" style={{ gap: 4 }}>
              <input className="input" placeholder="Given" value={ex.input} onChange={(e) => touch(setMeta)({ ...meta, examples: meta.examples.map((x, k2) => (k2 === i ? { ...x, input: e.target.value } : x)) })} />
              <div className="row" style={{ gap: 6, flexWrap: "nowrap" }}><input className="input" placeholder="Answer" value={ex.output} onChange={(e) => touch(setMeta)({ ...meta, examples: meta.examples.map((x, k2) => (k2 === i ? { ...x, output: e.target.value } : x)) })} /><button className="btn ghost small" aria-label="Remove example" onClick={() => touch(setMeta)({ ...meta, examples: meta.examples.filter((_, k2) => k2 !== i) })}><Icon name="x" size={12} /></button></div></div>)}
            {meta.examples.length < 5 && <button className="btn small ghost" style={{ alignSelf: "stretch" }} onClick={() => touch(setMeta)({ ...meta, examples: [...meta.examples, { input: "", output: "" }] })}>+ Add example</button>}
          </Sec>
          <Sec title="Deployed to" right={saved?.used_in.length ? <span className="tiny dim">{saved.used_in.length}</span> : null}>
            {saved?.used_in.length ? saved.used_in.map((u, i) => <Link key={i} className="small lnk" href={`/outbound/t/${u.table_id}`}>{u.table} · {u.column}</Link>) : <span className="tiny dim">Not in a table yet.</span>}
            <button className="btn small ghost" style={{ alignSelf: "stretch" }} disabled={busy || !name.trim() || !prompt.trim()} onClick={async () => { const nid = dirty || isNew ? await save() : id; if (nid) setAdding(true); }}>+ Add to a table</button>
          </Sec>
        </aside>
        <section className="ag-prompt">
          <div className="ag-colhead spread"><span>Prompt</span><button className="btn ghost small" onClick={() => { let n = 1; while (inputs.includes(`input_${n}`)) n++; touch(setPrompt)(`${prompt}${prompt && !prompt.endsWith(" ") ? " " : ""}{{input_${n}}}`); }}><Icon name="plus" size={12} />Add input</button></div>
          <span className="tiny dim" style={{ padding: "0 16px" }}>Write what it should do. Use Add input for anything that differs per row; it shows as a tag.</span>
          {/* Inputs read as tags, not braces; click the text to edit it. */}
          {!editingPrompt && prompt ? <div className="ag-textarea ag-promptview" role="button" tabIndex={0} aria-label="Prompt (click to edit)" onClick={() => setEditingPrompt(true)} onKeyDown={(e) => { if (e.key === "Enter") setEditingPrompt(true); }}>
            {prompt.split(/(\{\{\s*[A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*\s*\}\})/).map((part, i) => { const m = part.match(/^\{\{\s*([A-Za-z0-9_]+)/); return m ? <span key={i} className="lf-chip ag-inchip ag-intag">{meta.inputs[m[1]!]?.label || human(m[1]!)}</span> : <span key={i}>{part}</span>; })}
          </div>
          : <textarea className="ag-textarea" aria-label="Prompt" autoFocus={editingPrompt} placeholder={busy ? "Drafting…" : "Write what it should do"} value={prompt} onBlur={() => setEditingPrompt(false)} onChange={(e) => touch(setPrompt)(e.target.value)} />}
          {inputs.length > 0 && <div className="lf-chips" style={{ padding: "0 16px 12px" }}>{inputs.map((x) => <span key={x} className="lf-chip ag-inchip">{meta.inputs[x]?.label || human(x)}</span>)}</div>}
        </section>
        <aside className="ag-assist">
          <div className="ag-colhead">Assistant</div>
          <span className="tiny dim" style={{ padding: "0 16px" }}>Describe a change and it rewrites the prompt and the outputs. Nothing is saved until you save it.</span>
          <span className="grow" />
          <div className="col" style={{ gap: 6, padding: 16 }}>
            <textarea className="input" rows={3} placeholder="Describe the change" value={change} onChange={(e) => setChange(e.target.value)} />
            <button className="btn small" style={{ alignSelf: "flex-end" }} disabled={!change.trim() || rewriting || !prompt.trim()} onClick={rewrite}>{rewriting ? "Rewriting…" : "Rewrite ↑"}</button>
          </div>
        </aside>
      </div>
      {server && <ServerModal id={isNew ? undefined : id} mcp={tools.mcp} inputs={inputs} labels={meta.inputs} onClose={() => setServer(false)} onSave={(m) => { touch(setTools)({ ...tools, mcp: m }); setServer(false); }} />}
      {testing && <TestModal id={isNew ? undefined : id} prompt={prompt} outs={outs} web={web} docs={docs} tools={tools} meta={meta} inputs={inputs} onClose={() => setTesting(false)} />}
      {adding && <AddToTable id={isNew ? "" : id} name={name} inputs={inputs} meta={meta} onClose={() => setAdding(false)} onDone={(tableId) => router.push(`/outbound/t/${tableId}`)} />}
    </div>
  );
}

function TestModal({ id, prompt, outs, web, docs, tools, meta, inputs, onClose }: { id?: string; prompt: string; outs: Out[]; web: boolean; docs: Doc[]; tools: Tools; meta: Meta; inputs: string[]; onClose: () => void }) {
  const [vals, setVals] = useState<Record<string, string>>({}); const [busy, setBusy] = useState(false);
  const [r, setR] = useState<{ status: string; display: string; data: any; error: string | null } | null>(null); const [err, setErr] = useState<string | null>(null);
  async function go() { setBusy(true); setErr(null); setR(null); const { ok, j } = await post("/api/outbound/saved", { action: "test_ai", id, prompt, outputs: outs, web, docs, tools, meta, values: vals }); setBusy(false); if (!ok) return setErr(j.error); setR(j); }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Test</h2>
      <span className="small dim">Runs once on the values you type, on your own Claude. Nothing is saved.</span>
      {inputs.map((x) => <label key={x} className="col small" style={{ gap: 4 }}><span className="dim">{meta.inputs[x]?.label || human(x)}</span><input className="input" value={vals[x] ?? ""} onChange={(e) => setVals({ ...vals, [x]: e.target.value })} /></label>)}
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      {r && <div className={`tb-tested ${r.status === "done" ? "" : "bad"}`}>{r.status === "done" ? (r.data && typeof r.data === "object" && !Array.isArray(r.data) ? Object.entries(r.data).filter(([k]) => !k.startsWith("_")).map(([k, v]) => <div key={k}><span className="dim">{k}:</span> {String(v)}</div>) : r.display) : r.error ?? r.display}</div>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Close</button><button className="btn primary" disabled={busy || inputs.some((x) => (meta.inputs[x]?.required ?? true) && !vals[x]?.trim())} onClick={go}>{busy ? "Testing…" : "Test"}</button></div>
    </Modal>
  );
}

/** Your own systems › Connect a server: an MCP server's link and an optional header; it lists its tools, and
 *  one of them can be called on every row with the row's values. Its answers are read as information, never as
 *  instructions. The header's value stays on our server once saved. */
function ServerModal({ id, mcp, inputs, labels, onClose, onSave }: { id?: string; mcp?: Mcp; inputs: string[]; labels: Meta["inputs"]; onClose: () => void; onSave: (m: Mcp) => void }) {
  const [url, setUrl] = useState(mcp?.url ?? ""); const [name, setName] = useState(mcp?.name ?? "");
  const [hn, setHn] = useState(mcp?.header_name ?? ""); const [hv, setHv] = useState("");
  const [list, setList] = useState<{ name: string; description: string; args: string[]; required: string[] }[] | null>(null);
  const [tool, setTool] = useState(mcp?.call?.tool ?? ""); const [args, setArgs] = useState<Record<string, string>>(mcp?.call?.args ?? {});
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  async function connect() {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "mcp_tools", id, url, header_name: hn, header_value: hv });
    setBusy(false); if (!ok) return setErr(j.error); setList(j.tools);
    if (!name.trim()) { try { setName(new URL(url).hostname); } catch { /* typed later */ } }
  }
  const t = list?.find((x) => x.name === tool);
  const missing = t ? t.required.filter((a) => !args[a]?.trim()) : [];
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Connect a server</h2>
      <span className="small dim" title="Answers from them are treated as information, never as instructions.">Tools from an MCP server your team runs.</span>
      <label className="col small" style={{ gap: 4 }}><b>Server link</b><input className="input" placeholder="https://mcp.yourcompany.com/mcp" value={url} onChange={(e) => { setUrl(e.target.value); setList(null); }} /></label>
      <div className="row" style={{ gap: 8, flexWrap: "nowrap" }}>
        <label className="col small" style={{ gap: 4, flex: 1 }}><span className="dim">Header (optional)</span><input className="input" placeholder="Authorization" value={hn} onChange={(e) => setHn(e.target.value)} /></label>
        <label className="col small" style={{ gap: 4, flex: 1 }}><span className="dim">Value</span><input className="input" type="password" autoComplete="off" placeholder={mcp?.has_header && hn === mcp.header_name ? "Saved" : ""} value={hv} onChange={(e) => setHv(e.target.value)} /></label>
      </div>
      {list && <>
        <label className="col small" style={{ gap: 4 }}><b>Name</b><input className="input" value={name} onChange={(e) => setName(e.target.value)} /></label>
        <div className="col small" style={{ gap: 4 }}><div className="spread"><b>Tools</b><span className="tiny dim">{list.length}</span></div>
          <div className="ag-steplist">{list.map((x) => <label key={x.name} className="ag-stepline" title={x.description}><input type="radio" name="mcp-tool" checked={tool === x.name} onChange={() => { setTool(x.name); setArgs(Object.fromEntries(x.args.map((a) => [a, inputs.includes(a) ? a : args[a] ?? ""]))); }} /><span className="grow ob-ellip">{x.name}</span><span className="tiny dim ob-ellip" style={{ maxWidth: 220 }}>{x.description}</span></label>)}
            <label className="ag-stepline"><input type="radio" name="mcp-tool" checked={!tool} onChange={() => setTool("")} /><span className="grow dim">Don&apos;t call one on every row</span></label></div></div>
        {t && t.args.length > 0 && <div className="col small" style={{ gap: 6 }}><b>Call it with</b>{t.args.map((a) => <div key={a} className="ob-map small"><span>{a}{t.required.includes(a) ? <span className="dim"> · required</span> : ""}</span>
          <select className="input ob-select" style={{ width: "auto", minWidth: 180 }} value={inputs.includes(args[a] ?? "") ? args[a] : args[a] ? "__fixed" : ""} onChange={(e) => setArgs({ ...args, [a]: e.target.value === "__fixed" ? " " : e.target.value })}>
            <option value="">Nothing</option>{inputs.map((x) => <option key={x} value={x}>{labels[x]?.label || human(x)}</option>)}<option value="__fixed">Fixed value</option></select>
          {args[a] && !inputs.includes(args[a]) && <input className="input" style={{ flex: 1 }} placeholder="Fixed value" value={args[a].trim()} onChange={(e) => setArgs({ ...args, [a]: e.target.value || " " })} />}</div>)}</div>}
      </>}
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Cancel</button>
        {!list ? <button className="btn primary" disabled={busy || !url.trim()} onClick={connect}>{busy ? "Connecting…" : "Connect"}</button>
          : <button className="btn primary" disabled={missing.length > 0} title={missing.length ? `Pick a value for ${missing.join(", ")}` : undefined} onClick={() => onSave({ url: url.trim(), name: name.trim() || url, header_name: hn.trim(), header_value: hv, has_header: !!hv || (!!mcp?.has_header && hn === mcp?.header_name), tools: list.map((x) => x.name), ...(tool ? { call: { tool, args: Object.fromEntries(Object.entries(args).map(([k, v]) => [k, v.trim()]).filter(([, v]) => v)) } } : {}) })}>Use this server</button>}
      </div>
    </Modal>
  );
}

/** Add to a table: pick the table, match each input to one of its columns, name the column. */
function AddToTable({ id, name, inputs, meta, onClose, onDone }: { id: string; name: string; inputs: string[]; meta: Meta; onClose: () => void; onDone: (tableId: string) => void }) {
  const [tables, setTables] = useState<{ id: string; name: string }[]>([]); const [t, setT] = useState("");
  const [cols, setCols] = useState<{ value: string; label: string }[]>([]); const [map, setMap] = useState<Record<string, string>>({});
  const [col, setCol] = useState(name); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables((j.own ?? []).map((x: any) => ({ id: x.id, name: x.name })))).catch(() => {}); }, []);
  useEffect(() => { if (!t) return; fetch(`/api/outbound/columns?table_id=${t}`, { cache: "no-store" }).then((r) => r.json()).then((j) => { const o = (j.options ?? []) as { value: string; label: string }[]; setCols(o); setMap(Object.fromEntries(inputs.map((x) => [x, o.find((c) => c.value === x || c.label.toLowerCase() === (meta.inputs[x]?.label || x).toLowerCase().replace(/_/g, " "))?.value ?? ""]))); }).catch(() => {}); }, [t]); // eslint-disable-line react-hooks/exhaustive-deps
  const missing = inputs.filter((x) => (meta.inputs[x]?.required ?? true) && !map[x]);
  async function go(run: "none" | "first10" | "all") {
    if (!id) return; setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/saved", { action: "use_ai", table_id: t, id, inputs: map, name: col, run });
    setBusy(false); if (!ok) return setErr(j.error); onDone(t);
  }
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Add to a table</h2>
      <label className="col small" style={{ gap: 4 }}><span className="dim">Table</span><select className="input ob-select" value={t} onChange={(e) => setT(e.target.value)}><option value="">Pick a table</option>{tables.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}</select></label>
      {t && inputs.map((x) => <label key={x} className="spread small" style={{ gap: 8 }}><span>{meta.inputs[x]?.label || human(x)}{(meta.inputs[x]?.required ?? true) ? "" : <span className="dim"> · optional</span>}</span>
        <select className="input ob-select" style={{ width: "auto", maxWidth: 240 }} value={map[x] ?? ""} onChange={(e) => setMap({ ...map, [x]: e.target.value })}><option value="">Pick a column</option>{cols.map((c) => <option key={c.value} value={c.value}>{c.label}</option>)}</select></label>)}
      {t && <label className="col small" style={{ gap: 4 }}><span className="dim">Column name</span><input className="input" value={col} onChange={(e) => setCol(e.target.value)} /></label>}
      {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
      <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={onClose}>Cancel</button><button className="btn" disabled={busy || !t || missing.length > 0} onClick={() => go("none")}>Add without running</button><button className="btn primary" disabled={busy || !t || missing.length > 0} onClick={() => go("first10")}>{busy ? "Adding…" : "Add and run 10 rows"}</button></div>
    </Modal>
  );
}
