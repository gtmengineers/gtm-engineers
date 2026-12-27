"use client";
// Company › Brand › Proof: the proof library landing pages pick from (case studies, logos, quotes, stats, ebooks), each
// tagged by industry, persona, size and stage, with a source link. Only approved items are used on pages.
// One read on open (GET /api/abm/proof); edits save on "Save proof".
import { useEffect, useMemo, useState } from "react";
import { CheckChips, Section, Skel } from "@/components/ui";
import { Icon } from "@/components/icons";
import { faviconUrl, isDemoDomain, isPlaceholderIcon, logoSrc } from "@/lib/logo";
import { PROOF_KINDS, PROOF_KIND_LABEL, SIZES, STAGES, approvalProblem, type ProofItem, type ProofKind } from "@/lib/lp-proof";

type Ebook = { id: string; title: string; editions: { id: string; name: string; industries: string[] }[] };
type Draft = Partial<ProofItem> & { kind: ProofKind; tags: ProofItem["tags"]; stats: ProofItem["stats"] };
const EMPTY = (kind: ProofKind = "case"): Draft => ({ kind, customer: "", title: "", stats: [], tags: { industries: [], personas: [], sizes: [], stages: [] }, approved: false });
const INK = ["#1e3a8a", "#0b3d91", "#97144d", "#14532d", "#7c2d12", "#3730a3", "#0e7490", "#b45309"];
const inkOf = (s: string) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return INK[h % INK.length]!; };
const initials = (s: string) => s.replace(/[^\p{L}\p{N} ]/gu, "").split(/\s+/).filter(Boolean).map((x) => x[0]).join("").slice(0, 2).toUpperCase() || "•";
const fav = (d?: string) => (d ? faviconUrl(d, 128) : "");
const KIND_PLURAL: Record<ProofKind, string> = { case: "Case studies", logo: "Logos", quote: "Quotes", stat: "Stats", asset: "Ebooks" };

async function api(path: string, method = "GET", body?: unknown) {
  const r = await fetch(path, { method, headers: body ? { "content-type": "application/json" } : undefined, body: body ? JSON.stringify(body) : undefined, cache: "no-store" });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "That didn't work. Try again.");
  return j;
}

export function ProofLibrary() {
  const [items, setItems] = useState<ProofItem[] | null>(null); const [books, setBooks] = useState<Ebook[]>([]);
  const [err, setErr] = useState(""); const [kind, setKind] = useState<ProofKind | "all">("all"); const [ind, setInd] = useState("");
  const [open, setOpen] = useState<Draft | null>(null); const [note, setNote] = useState(""); const [link, setLink] = useState(""); const [busy, setBusy] = useState("");
  useEffect(() => { api("/api/abm/proof").then((j) => { setItems(j.items); setBooks(j.ebooks ?? []); }).catch((e) => { setErr(e.message); setItems([]); }); }, []);
  const industries = useMemo(() => [...new Set((items ?? []).flatMap((p) => p.tags.industries))].sort(), [items]);
  const shown = (items ?? []).filter((p) => (kind === "all" || p.kind === kind) && (!ind || p.tags.industries.includes(ind)))
    .sort((a, b) => PROOF_KINDS.indexOf(a.kind) - PROOF_KINDS.indexOf(b.kind) || Number(b.approved) - Number(a.approved) || (a.customer || a.title).localeCompare(b.customer || b.title));
  const count = (k: ProofKind) => (items ?? []).filter((p) => p.kind === k).length;

  async function doImport(from: "site" | "brain" | "link") {
    setBusy(from); setNote("");
    try {
      const j = await api("/api/abm/proof", "POST", { import: from, ...(from === "link" ? { url: link } : {}) });
      setItems((cur) => [...j.items, ...(cur ?? [])]); if (from === "link") setLink("");
      setNote(j.items.length ? `Added ${j.items.length} · check each one and approve it` : j.skipped ? "Already in the library" : "Nothing new found");
      if (j.items.length === 1) setOpen({ ...j.items[0] });
    } catch (e) { setNote((e as Error).message); }
    setBusy("");
  }
  const saved = (p: ProofItem) => setItems((cur) => { const has = (cur ?? []).some((x) => x.id === p.id); return has ? cur!.map((x) => (x.id === p.id ? p : x)) : [p, ...(cur ?? [])]; });

  return (
    <Section title={<span title="Case studies, logos, quotes, stats and ebooks your pages pick from. Only approved items with a source are used.">Proof</span>}
      action={<button className="btn small primary" onClick={() => setOpen(EMPTY(kind === "all" ? "case" : kind))}><Icon name="plus" size={13} />Add proof</button>}>
      <style>{`
        .pl-bar{display:flex;gap:8px;align-items:center;flex-wrap:wrap;margin-bottom:12px}.pl-bar .sp{flex:1}.pl-bar .chips{flex-wrap:nowrap;overflow-x:auto;max-width:100%}
        .pl-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(232px,1fr));gap:12px}
        .pl-card{display:flex;flex-direction:column;gap:8px;text-align:left;padding:14px;border-radius:12px;background:var(--n0);box-shadow:var(--ring);border:0;cursor:pointer;min-height:168px;font:inherit;color:inherit}
        .pl-card:hover{box-shadow:var(--ring2),var(--lift)}
        .pl-top{display:flex;gap:10px;align-items:center;min-width:0}.pl-logo{width:34px;height:34px;border-radius:9px;flex:none;display:grid;place-items:center;color:#fff;font-weight:800;font-size:12px;overflow:hidden;background:var(--n100)}
        .pl-logo img{width:100%;height:100%;object-fit:contain;background:#fff}.pl-co{font-weight:600;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
        .pl-t{font-weight:600;line-height:1.35;display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
        .pl-q{color:var(--ink2);font-size:var(--t-sm);line-height:1.45;display:-webkit-box;-webkit-line-clamp:3;-webkit-box-orient:vertical;overflow:hidden}
        .pl-stats{display:flex;gap:6px;flex-wrap:wrap}.pl-stat{background:var(--n50);border-radius:8px;padding:4px 8px;font-size:var(--t-sm)}.pl-stat b{margin-right:4px}
        .pl-foot{margin-top:auto;display:flex;gap:6px;align-items:center;flex-wrap:wrap}.pl-cover{height:64px;border-radius:6px 9px 9px 6px;background:linear-gradient(160deg,#1f2a7a,var(--acc));color:#fff;padding:8px 10px;font-weight:800;font-size:12px;line-height:1.2;display:flex;align-items:flex-end}
        .pl-form{display:grid;gap:10px}.pl-form label{display:grid;gap:4px;font-size:var(--t-sm);color:var(--ink2)}.pl-two{display:grid;grid-template-columns:1fr 1fr;gap:10px}
        .pl-statrow{display:grid;grid-template-columns:120px 1fr 28px;gap:6px}
        @media (max-width:640px){.pl-two{grid-template-columns:1fr}.pl-grid{grid-template-columns:1fr}}
      `}</style>
      <div className="pl-bar">
        <div className="chips" role="tablist" aria-label="Type">
          <button className={kind === "all" ? "on" : ""} onClick={() => setKind("all")}>All {items ? items.length : ""}</button>
          {PROOF_KINDS.map((k) => <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{KIND_PLURAL[k]} {items ? count(k) : ""}</button>)}
        </div>
        <select aria-label="Industry" className="input" style={{ width: "auto" }} value={ind} onChange={(e) => setInd(e.target.value)}>
          <option value="">All industries</option>{industries.map((x) => <option key={x}>{x}</option>)}
        </select>
        <span className="sp" />
        <button className="btn small" disabled={!!busy} title="Customer results found when we read your site" onClick={() => doImport("site")}>{busy === "site" ? "Importing…" : "Import from your site"}</button>
        <button className="btn small" disabled={!!busy} title="Customer results you added in Brain" onClick={() => doImport("brain")}>{busy === "brain" ? "Importing…" : "Import from Brain"}</button>
        <input aria-label="Customer story link" className="input" style={{ width: 220 }} placeholder="Paste a customer story link" value={link} onChange={(e) => setLink(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && link.trim()) doImport("link"); }} />
        <button className="btn small" disabled={!!busy || !link.trim()} onClick={() => doImport("link")}>{busy === "link" ? "Reading…" : "Read story"}</button>
      </div>
      {note && <div className="small dim" style={{ marginBottom: 10 }}>{note}</div>}
      {err && <div className="small" style={{ color: "var(--er)", marginBottom: 10 }}>{err}</div>}
      {!items ? <div className="pl-grid">{[0, 1, 2, 3].map((i) => <Skel key={i} h={168} r={12} />)}</div>
        : !shown.length ? <div className="small dim" style={{ padding: "18px 0" }}>{items.length ? "Nothing matches these filters" : "No proof yet. Import from your site, paste a customer story link, or add one."}</div>
        : <div className="pl-grid">{shown.map((p) => <Card key={p.id} p={p} book={books.find((b) => b.id === p.assetId)} onOpen={() => setOpen({ ...p })} />)}</div>}
      {open && <Editor d={open} books={books} onClose={() => setOpen(null)} onSaved={(p) => { saved(p); setOpen(null); }} onDeleted={(id) => { setItems((c) => (c ?? []).filter((x) => x.id !== id)); setOpen(null); }} />}
    </Section>
  );
}

/** Their logo, else initials on a color; the icon service's globe counts as no logo (lib/logo.ts). */
function Logo({ p }: { p: Pick<ProofItem, "logo" | "domain" | "customer" | "title"> }) {
  const src = logoSrc({ src: p.logo || fav(p.domain), domain: p.domain }, isDemoDomain); const name = p.customer || p.title;
  const [st, setSt] = useState<{ src: string; s: "load" | "ok" | "bad" }>({ src, s: "load" }); const s = st.src === src ? st.s : "load";
  return <span className="pl-logo" style={{ position: "relative", ...(s === "ok" ? {} : { background: inkOf(name) }) }}>{s !== "ok" && initials(name)}
    {src && s !== "bad" && <img src={src} alt="" referrerPolicy="no-referrer" style={s === "ok" ? undefined : { position: "absolute", visibility: "hidden" }}
      onLoad={(e) => setSt({ src, s: isPlaceholderIcon(src, e.currentTarget.naturalWidth) ? "bad" : "ok" })} onError={() => setSt({ src, s: "bad" })} />}</span>;
}
function Card({ p, book, onOpen }: { p: ProofItem; book?: Ebook; onOpen: () => void }) {
  const problem = p.approved ? null : approvalProblem(p);
  return (
    <button className="pl-card" onClick={onOpen} title="Open">
      {p.kind === "asset" ? <div className="pl-cover">{p.title}</div>
        : <div className="pl-top"><Logo p={p} /><div style={{ minWidth: 0 }}><div className="pl-co">{p.customer || p.title}</div><div className="small dim">{PROOF_KIND_LABEL[p.kind]}</div></div></div>}
      {p.kind === "case" && <div className="pl-t">{p.title}</div>}
      {p.kind === "quote" && <div className="pl-q">“{p.quote}”{p.person ? ` · ${p.person}` : ""}</div>}
      {p.kind === "asset" && <div className="small dim">{book ? `${book.editions.length + 1} editions · ${["Base", ...book.editions.map((e) => e.name.replace(/ edition$/i, ""))].join(", ")}` : "Ebook or report"}</div>}
      {(p.kind === "case" || p.kind === "stat") && p.stats.length > 0 && <div className="pl-stats">{p.stats.slice(0, p.kind === "stat" ? 1 : 3).map((s, i) => <span key={i} className="pl-stat"><b>{s.value}</b>{s.label}</span>)}</div>}
      <div className="pl-foot">
        {p.approved ? <span className="tag good"><Icon name="check" size={11} />Approved</span> : <span className="tag warn" title={problem ?? "Check it, then approve it"}>{problem ? "Needs a source" : "Not approved"}</span>}
        {p.tags.industries.slice(0, 2).map((x) => <span key={x} className="tag mute">{x}</span>)}
        {p.tags.industries.length > 2 && <span className="tag mute" title={p.tags.industries.slice(2).join(", ")}>+{p.tags.industries.length - 2}</span>}
      </div>
    </button>
  );
}

const list = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);
function Editor({ d: d0, books, onClose, onSaved, onDeleted }: { d: Draft; books: Ebook[]; onClose: () => void; onSaved: (p: ProofItem) => void; onDeleted: (id: string) => void }) {
  const [d, setD] = useState<Draft>(d0); const [err, setErr] = useState(""); const [saving, setSaving] = useState(false);
  const [inds, setInds] = useState(d0.tags.industries.join(", ")); const [pers, setPers] = useState(d0.tags.personas.join(", "));
  const set = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));
  const problem = approvalProblem({ ...EMPTY(), ...d, title: d.title ?? "", customer: d.customer ?? "" } as ProofItem);
  const book = books.find((b) => b.id === d.assetId);
  async function save() {
    setSaving(true); setErr("");
    const body = { ...d, tags: { ...d.tags, industries: list(inds), personas: list(pers) } };
    try { const j = d.id ? await api(`/api/abm/proof/${d.id}`, "PATCH", body) : await api("/api/abm/proof", "POST", body); onSaved(j.item); }
    catch (e) { setErr((e as Error).message); setSaving(false); }
  }
  async function remove() { if (!d.id) return onClose(); try { await api(`/api/abm/proof/${d.id}`, "DELETE"); onDeleted(d.id); } catch (e) { setErr((e as Error).message); } }
  const f = (k: keyof ProofItem, label: string, o: { ph?: string; long?: boolean; hint?: string } = {}) => (
    <label title={o.hint}>{label}{o.long ? <textarea className="input" rows={3} value={String(d[k] ?? "")} placeholder={o.ph} onChange={(e) => set({ [k]: e.target.value } as Partial<Draft>)} />
      : <input className="input" value={String(d[k] ?? "")} placeholder={o.ph} onChange={(e) => set({ [k]: e.target.value } as Partial<Draft>)} />}</label>
  );
  return (
    <>
      <div className="scrim" onClick={onClose} />
      <aside className="drawer" role="dialog" aria-modal="true" aria-label="Proof">
        <div className="row" style={{ justifyContent: "space-between" }}><b style={{ fontSize: 16 }}>{d.id ? "Edit proof" : "Add proof"}</b><button className="btn ghost small" title="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
        <div className="seg" role="radiogroup" aria-label="Type">{PROOF_KINDS.map((k) => <button key={k} className={d.kind === k ? "on" : ""} onClick={() => set({ kind: k })}>{PROOF_KIND_LABEL[k]}</button>)}</div>
        <div className="pl-form">
          {d.kind !== "asset" && <div className="pl-two">{f("customer", "Customer", { ph: "Bosch Mobility" })}{f("domain", "Website", { ph: "bosch-mobility.com", hint: "Shows their logo" })}</div>}
          {f("title", d.kind === "case" ? "Headline" : d.kind === "asset" ? "Title" : "Short label", { ph: d.kind === "case" ? "Bosch Mobility cut contract cycle time 41% across 14 plants" : "" })}
          {(d.kind === "case" || d.kind === "stat") && <div className="col" style={{ gap: 6 }}>
            <span className="small dim">{d.kind === "stat" ? "The number" : "Numbers (3–4)"}</span>
            {[...d.stats, ...(d.stats.length < (d.kind === "stat" ? 1 : 4) ? [{ value: "", label: "" }] : [])].map((s, i) => (
              <div key={i} className="pl-statrow">
                <input aria-label="Number" className="input" placeholder="41%" value={s.value} onChange={(e) => { const st = [...d.stats]; st[i] = { ...s, value: e.target.value }; set({ stats: st }); }} />
                <input aria-label="What it means" className="input" placeholder="faster cycle time" value={s.label} onChange={(e) => { const st = [...d.stats]; st[i] = { ...s, label: e.target.value }; set({ stats: st }); }} />
                <button className="btn ghost small" title="Remove" onClick={() => set({ stats: d.stats.filter((_, j) => j !== i) })}><Icon name="x" size={12} /></button>
              </div>))}
          </div>}
          {d.kind === "case" && f("story", "Story", { long: true, ph: "What they had before, what changed, how fast" })}
          {(d.kind === "case" || d.kind === "quote") && <>{f("quote", "Quote", { long: true })}<div className="pl-two">{f("person", "Who said it", { ph: "Sarah Lee" })}{f("role", "Their role", { ph: "Head of Procurement" })}</div></>}
          {d.kind !== "asset" && <div className="pl-two">{f("logo", "Logo link", { ph: "https://…" })}{f("photo", "Photo link", { ph: "https://…" })}</div>}
          {d.kind === "asset" && <label>Ebook<select className="input" value={d.assetId ?? ""} onChange={(e) => set({ assetId: e.target.value || undefined })}><option value="">None</option>{books.map((b) => <option key={b.id} value={b.id}>{b.title}</option>)}</select></label>}
          {book && <div className="row" style={{ gap: 6, flexWrap: "wrap" }}><a className="btn small primary" href={`/pages/ebooks/${book.id}`} title="Its chapters and its editions (Base, one per audience)"><Icon name="pen" size={12} />Edit ebook and editions</a>{[{ id: "base", name: "Base edition" }, ...book.editions].map((e) => <a key={e.id} className="btn small" href={`/api/abm/lp/ebooks/${book.id}/preview?edition=${e.id}`} target="_blank" rel="noopener"><Icon name="eye" size={12} />{e.name}</a>)}</div>}
          <label title="Comma between each">Industries<input className="input" value={inds} placeholder="Manufacturing, Automotive" onChange={(e) => setInds(e.target.value)} /></label>
          <label title="Comma between each">Personas<input className="input" value={pers} placeholder="Procurement, Legal" onChange={(e) => setPers(e.target.value)} /></label>
          <div className="col" style={{ gap: 4 }}><span className="small dim">Company size</span><CheckChips label="Company size" options={SIZES.map((s) => ({ value: s.key, label: s.label }))} value={d.tags.sizes} onChange={(v) => set({ tags: { ...d.tags, sizes: v } })} /></div>
          <div className="col" style={{ gap: 4 }}><span className="small dim">Stage</span><CheckChips label="Stage" options={STAGES.map((s) => ({ value: s.key, label: s.label }))} value={d.tags.stages} onChange={(v) => set({ tags: { ...d.tags, stages: v } })} /></div>
          {f("source", "Source link", { ph: "https://yoursite.com/customers/…", hint: "Needed to approve: where this is published" })}
          <label className="row" style={{ gap: 8, display: "flex", alignItems: "center" }} title={problem ?? "Pages may use it"}>
            <input type="checkbox" checked={!!d.approved} disabled={!!problem && !d.approved} onChange={(e) => set({ approved: e.target.checked })} />Approved for pages{problem && !d.approved ? <span className="small dim">· {problem}</span> : null}
          </label>
        </div>
        {err && <div className="small" style={{ color: "var(--er)" }}>{err}</div>}
        <div className="row" style={{ gap: 8, marginTop: "auto" }}>
          <button className="btn primary" disabled={saving} onClick={save}>{saving ? "Saving…" : "Save proof"}</button>
          {d.id && <button className="btn ghost" onClick={remove}>Remove from library</button>}
          {d.source && <a className="btn ghost" href={d.source} target="_blank" rel="noopener"><Icon name="link" size={12} />Open source</a>}
        </div>
      </aside>
    </>
  );
}
