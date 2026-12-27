"use client";
// AI context: context pieces (title, icon, Markdown) reused in tables; + Add Context (Manual Entry or Generate), the ICP
// Generator (website + description → clarifying questions → the ICP → saved) and the Website Context Generator.
// Generating runs on the customer's own Claude.
import { useCallback, useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { post } from "./outbound-agent";
import { Modal } from "./shell";
import { Icon } from "./icons";
import { Empty, ErrorLine } from "./ui";
import { cents } from "@/lib/money";

export type Ctx = { id: string; title: string; icon: string | null; body: string; source: string; updated_at: string };
type Q = { id: string; question: string; options: string[]; multi: boolean };
const SOURCE: Record<string, string> = { manual: "Manual", icp: "ICP Generator", website: "Website" };
const plain = (md: string) => md.replace(/^#\s.*\n?/, "").replace(/^#+\s*/gm, "").replace(/[*_`>]/g, "").replace(/^\s*-\s*/gm, "· ").replace(/\n+/g, " ").trim();
const day = (d: string) => new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" });

export function CtxIcon({ icon, size = 28 }: { icon: string | null; size?: number }) {
  if (icon && /^https:\/\//i.test(icon)) return <img className="ac-icon" src={icon} alt="" width={size} height={size} />;
  return <span className="ac-icon" style={{ width: size, height: size, fontSize: size * 0.55 }}>{icon || "📝"}</span>;
}

export function AiContexts({ onMode }: { onMode?: (generating: boolean) => void } = {}) {
  const [list, setList] = useState<Ctx[] | null>(null); const [readCr, setReadCr] = useState(1);
  const [err, setErr] = useState<string | null>(null);
  const [mode, setMode] = useState<"list" | "icp">("list");
  const [edit, setEdit] = useState<Partial<Ctx> | null>(null); const [tab, setTab] = useState<"generate" | "manual">("manual");
  const [use, setUse] = useState<Ctx | null>(null);
  const load = useCallback(() => fetch("/api/outbound/contexts", { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j.error) setErr(j.error); else { setList(j.contexts ?? []); setReadCr(j.read_credits ?? 1); } }).catch(() => setErr("Couldn't load")), []);
  useEffect(() => { load(); }, [load]);
  useEffect(() => { onMode?.(mode === "icp"); }, [mode]); // eslint-disable-line react-hooks/exhaustive-deps
  async function remove(c: Ctx) { if (!confirm(`Delete “${c.title}”?`)) return; await post("/api/outbound/contexts", { action: "delete", id: c.id }); load(); }

  if (mode === "icp") return <IcpGenerator readCredits={readCr} onCancel={() => setMode("list")} onSaved={() => { load(); }} onDone={() => setMode("list")} onUse={(c) => { setMode("list"); setUse(c); }} />;
  return (
    <div className="col" style={{ gap: 12 }}>
      <div className="row" style={{ gap: 8 }}>
        <button className="btn primary" onClick={() => { setEdit({}); setTab("generate"); }}><Icon name="plus" size={14} />Add context</button>
        <button className="btn ac-icpbtn" onClick={() => setMode("icp")}><span className="ac-target"><Icon name="target" size={14} /></span>ICP Generator</button>
      </div>
      {err && <ErrorLine>{err}</ErrorLine>}
      {!list ? <div className="ac-grid">{[0, 1, 2].map((i) => <div key={i} className="ac-card skel" style={{ height: 120 }} />)}</div>
        : !list.length ? <Empty icon="sparkles" title="No contexts found. Create one to get started." />
        : <div className="ac-grid">{list.map((c) => (
          <div key={c.id} className="ac-card">
            <div className="row" style={{ gap: 10, flexWrap: "nowrap" }}>
              <CtxIcon icon={c.icon} />
              <div className="col" style={{ gap: 1, minWidth: 0, flex: 1 }}><b className="small ac-title">{c.title}</b><span className="tiny dim">{SOURCE[c.source] ?? "Manual"} · {day(c.updated_at)}</span></div>
            </div>
            <p className="small dim ac-prev">{plain(c.body).slice(0, 220)}</p>
            <div className="row" style={{ gap: 6 }}>
              <button className="btn small" onClick={() => setUse(c)} title="Adds a column that rates each row against it">Use in a table</button>
              <button className="btn ghost small" onClick={() => { setEdit(c); setTab("manual"); }}>Edit</button>
              <span className="grow" />
              <button className="btn ghost small" aria-label={`Delete ${c.title}`} title="Delete" onClick={() => remove(c)}><Icon name="x" size={13} /></button>
            </div>
          </div>))}</div>}
      {edit && <AddContext start={edit} tab={tab} setTab={setTab} readCredits={readCr} onClose={() => setEdit(null)} onSaved={() => { setEdit(null); load(); }} onIcp={() => { setEdit(null); setMode("icp"); }} />}
      {use && <UseInTable ctx={use} onClose={() => setUse(null)} />}
    </div>
  );
}

/** "Add New Knowledge Piece": Generate business context with AI | Manual Entry. */
export function AddContext({ start, tab, setTab, readCredits, onClose, onSaved, onIcp }: { start: Partial<Ctx>; tab: "generate" | "manual"; setTab: (t: "generate" | "manual") => void; readCredits: number; onClose: () => void; onSaved: () => void; onIcp: () => void }) {
  const [v, setV] = useState({ title: start.title ?? "", icon: start.icon ?? "", body: start.body ?? "", source: start.source ?? "manual" });
  const [site, setSite] = useState(""); const [busy, setBusy] = useState<string | null>(null); const [err, setErr] = useState<string | null>(null);
  async function save() {
    setBusy("save"); setErr(null);
    const { ok, j } = await post("/api/outbound/contexts", { action: "save", context: { id: start.id, ...v } });
    setBusy(null); if (!ok) return setErr(j.error); onSaved();
  }
  async function fromSite() {
    setBusy("site"); setErr(null);
    const { ok, j } = await post("/api/outbound/contexts", { action: "website", website: site });
    setBusy(null); if (!ok) return setErr(j.error);
    setV({ title: j.title, icon: j.icon, body: j.body, source: "website" }); setTab("manual");
  }
  return (
    <Modal onClose={onClose} wide>
      <div className="col" style={{ gap: 14 }}>
        <b>{start.id ? "Edit context" : "Add context"}</b>
        {!start.id && <div className="tabs ac-tabs">
          <button className={tab === "generate" ? "on" : ""} onClick={() => setTab("generate")}>Paste a link or describe it</button>
          <button className={tab === "manual" ? "on" : ""} onClick={() => setTab("manual")}>Write it yourself</button>
        </div>}
        {tab === "generate" && !start.id ? (
          <div className="col" style={{ gap: 10 }}>
            <div className="ac-gen">
              <div className="row" style={{ gap: 8 }}><span className="ac-icon" style={{ width: 28, height: 28 }}><Icon name="globe" size={15} /></span><b className="small">From a website</b></div>
              <span className="tiny dim">Reads a website: pain points, ICP, a context document.</span>
              <div className="row" style={{ gap: 8, flexWrap: "nowrap" }}>
                <input className="input" aria-label="Website" placeholder="example.com" value={site} onChange={(e) => setSite(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && site.trim()) fromSite(); }} />
                <button className="btn primary" disabled={!site.trim() || !!busy} onClick={fromSite}>{busy === "site" ? "Reading…" : "Generate context"}</button>
              </div>
              <span className="tiny dim">about {cents(readCredits)} · your Claude writes it</span>
            </div>
            <button className="ac-gen ac-genbtn" onClick={onIcp}>
              <div className="row" style={{ gap: 8 }}><span className="ac-target"><Icon name="target" size={14} /></span><b className="small">ICP Creator</b></div>
              <span className="tiny dim">Your ICP hypothesis, 3–5 clarifying questions, then segmented ICP profiles with fit signals.</span>
            </button>
          </div>
        ) : (
          <div className="col" style={{ gap: 10 }}>
            <label className="ob-field"><span>Title</span><input className="input" placeholder="My Context" value={v.title} onChange={(e) => setV({ ...v, title: e.target.value })} /></label>
            <label className="ob-field"><span>Context</span><textarea className="input ac-md" rows={12} placeholder="What your AI should know" value={v.body} onChange={(e) => setV({ ...v, body: e.target.value })} /></label>
          </div>
        )}
        {err && <ErrorLine>{err}</ErrorLine>}
        <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}>
          <button className="btn ghost" onClick={onClose}>Cancel</button>
          {(tab === "manual" || start.id) && <button className="btn primary" disabled={!!busy || !v.title.trim() || !v.body.trim()} onClick={save}>{busy === "save" ? "Saving…" : start.id ? "Save changes" : "Save context"}</button>}
        </div>
      </div>
    </Modal>
  );
}

/** ICP Generator, inline (replaces the list): Step 1 of 4. */
export function IcpGenerator({ readCredits, onCancel, onSaved, onDone, onUse }: { readCredits: number; onCancel: () => void; onSaved: () => void; onDone: () => void; onUse: (c: Ctx) => void }) {
  const [step, setStep] = useState(1);
  const [site, setSite] = useState(""); const [desc, setDesc] = useState("");
  const [qs, setQs] = useState<Q[]>([]); const [ans, setAns] = useState<Record<string, string[]>>({}); const [other, setOther] = useState<Record<string, string>>({});
  const [icp, setIcp] = useState<{ title: string; body: string; fields: any } | null>(null);
  const [saved, setSaved] = useState<Ctx | null>(null);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const call = async (body: any) => { setBusy(true); setErr(null); const r = await post("/api/outbound/contexts", body); setBusy(false); if (!r.ok) setErr(r.j.error ?? "Something went wrong"); return r.ok ? r.j : null; };
  async function next1() { const j = await call({ action: "icp_questions", website: site, description: desc }); if (j) { setQs(j.questions); setAns({}); setOther({}); setStep(2); } }
  async function next2() {
    const answers = qs.map((q) => ({ question: q.question, answer: [...(ans[q.id] ?? []), other[q.id]?.trim()].filter(Boolean).join(", ") }));
    const j = await call({ action: "icp_generate", website: site, description: desc, answers }); if (j) { setIcp(j); setStep(3); }
  }
  async function save() { const j = await call({ action: "icp_save", title: icp!.title, body: icp!.body, fields: icp!.fields }); if (j) { setSaved(j.context); setStep(4); onSaved(); } }
  const pick = (q: Q, o: string) => setAns((a) => { const cur = a[q.id] ?? []; return { ...a, [q.id]: q.multi ? (cur.includes(o) ? cur.filter((x) => x !== o) : [...cur, o]) : [o] }; });
  const f = icp?.fields ?? {};
  return (
    <div className="card ac-wiz">
      <div className="ac-prog"><span style={{ width: `${step * 25}%` }} /></div>
      <span className="tiny dim">Step {step} of 4</span>
      {step === 1 && <>
        <div className="col" style={{ gap: 2 }}><b>Tell us about your ICP</b><span className="small dim">Add a website and/or a short ICP description.</span></div>
        <label className="ob-field"><span>Your website</span><span className="ac-site"><Icon name="globe" size={14} /><input aria-label="Your website" placeholder="example.com" value={site} onChange={(e) => setSite(e.target.value)} /></span></label>
        <label className="ob-field"><span>Who they are (optional)</span><textarea className="input" rows={4} placeholder="Describe your ICP — who they are, what they do, and what problems they have." value={desc} onChange={(e) => setDesc(e.target.value)} /></label>
      </>}
      {step === 2 && <>
        <div className="col" style={{ gap: 2 }}><b>A few questions</b><span className="small dim">Pick what fits; add your own.</span></div>
        {qs.map((q) => <div key={q.id} className="col" style={{ gap: 6 }}>
          <span className="small"><b>{q.question}</b>{q.multi && <span className="tiny dim"> · pick any</span>}</span>
          <div className="chips">{q.options.map((o) => <button key={o} className={(ans[q.id] ?? []).includes(o) ? "on" : ""} onClick={() => pick(q, o)}>{o}</button>)}</div>
          <input className="input ac-other" aria-label={`Other answer to: ${q.question}`} placeholder="Something else" value={other[q.id] ?? ""} onChange={(e) => setOther({ ...other, [q.id]: e.target.value })} />
        </div>)}
      </>}
      {step === 3 && icp && <>
        <div className="col" style={{ gap: 2 }}><b>Your ICP</b><span className="small dim">Change anything, then save.</span></div>
        <label className="ob-field"><span>Title</span><input className="input" value={icp.title} onChange={(e) => setIcp({ ...icp, title: e.target.value })} /></label>
        <div className="row tiny" style={{ gap: 6, flexWrap: "wrap" }}>
          {(f.industries ?? []).map((x: string) => <span key={`i${x}`} className="tag mute">{x}</span>)}
          {f.employees_min && <span className="tag mute">{f.employees_min}–{f.employees_max ?? "any"} people</span>}
          {(f.countries ?? []).map((x: string) => <span key={`c${x}`} className="tag mute">{x}</span>)}
          {(f.titles ?? []).map((x: string) => <span key={`t${x}`} className="tag acc">{x}</span>)}
        </div>
        <label className="ob-field"><span>Context</span><textarea className="input ac-md" rows={16} value={icp.body} onChange={(e) => setIcp({ ...icp, body: e.target.value })} /></label>
      </>}
      {step === 4 && saved && <>
        <div className="row" style={{ gap: 10 }}><CtxIcon icon={saved.icon} /><div className="col" style={{ gap: 1 }}><b>{saved.title}</b><span className="small dim">Saved as a context and an ICP.</span></div></div>
        <span className="small dim">Score against ICP and plays can pick it now.</span>
      </>}
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
        {busy && <span className="small dim row" style={{ gap: 6 }}><span className="pl-spin" />{step === 1 ? "Reading…" : "Your Claude is writing…"}</span>}
        {step === 1 && site.trim() && !busy && <span className="tiny dim" title="Reading the website">about {cents(readCredits)}</span>}
        {step < 4 && <button className="btn ghost" disabled={busy} onClick={step === 1 ? onCancel : () => setStep(step - 1)}>{step === 1 ? "Cancel" : "Back"}</button>}
        {step === 1 && <button className="btn primary" disabled={busy || (!site.trim() && !desc.trim())} onClick={next1}>Next</button>}
        {step === 2 && <button className="btn primary" disabled={busy || !qs.some((q) => (ans[q.id] ?? []).length || other[q.id]?.trim())} onClick={next2}>Write my ICP</button>}
        {step === 3 && <button className="btn primary" disabled={busy || !icp?.title.trim() || !icp?.body.trim()} onClick={save}>Save ICP</button>}
        {step === 4 && <><button className="btn" onClick={() => saved && onUse(saved)}>Use in a table</button><button className="btn primary" onClick={onDone}>Done</button></>}
      </div>
    </div>
  );
}

/** Pick a table; it gets a column that rates each row against the context. */
function UseInTable({ ctx, onClose }: { ctx: Ctx; onClose: () => void }) {
  const router = useRouter();
  const [tables, setTables] = useState<{ id: string; name: string; row_count: number }[] | null>(null);
  const [find, setFind] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { fetch("/api/outbound/tables", { cache: "no-store" }).then((r) => r.json()).then((j) => setTables(j.own ?? [])).catch(() => setTables([])); }, []);
  async function go(id: string) {
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/outbound/contexts", { action: "use", id: ctx.id, table_id: id });
    if (!ok) { setBusy(false); return setErr(j.error); }
    router.push(`/outbound/t/${id}`);
  }
  const rows = (tables ?? []).filter((t) => !find.trim() || t.name.toLowerCase().includes(find.trim().toLowerCase()));
  return (
    <Modal onClose={onClose}>
      <div className="col" style={{ gap: 10 }}>
        <div className="col" style={{ gap: 2 }}><b>Use “{ctx.title}” in a table</b><span className="small dim">Adds a column: Tier 1, 2, 3 or Not a fit, with the reason.</span></div>
        <span className="tb-fsearch"><Icon name="search" size={13} /><input aria-label="Search tables" placeholder="Search tables..." value={find} onChange={(e) => setFind(e.target.value)} /></span>
        <div className="col ac-pick">{!tables ? <span className="small dim">Loading…</span> : !rows.length ? <span className="small dim">No tables</span> : rows.map((t) => <button key={t.id} className="ob-pick ob-pick2 tb-item" disabled={busy} onClick={() => go(t.id)}>
          <span className="ob-pi t-n"><Icon name="table" size={14} /></span><span className="col" style={{ gap: 1, flex: 1, minWidth: 0 }}><span>{t.name}</span><span className="tiny dim">{Number(t.row_count).toLocaleString("en-US")} rows</span></span></button>)}</div>
        {err && <ErrorLine>{err}</ErrorLine>}
        <div className="spread"><span className="tiny dim">about $0.0005/row when it runs</span><button className="btn" onClick={onClose}>Cancel</button></div>
      </div>
    </Modal>
  );
}
