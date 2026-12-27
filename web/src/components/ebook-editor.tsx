"use client";
// The ebook editor: /pages/ebooks/<id>, opened from Company › Brand › Proof. The block document (cover, intro,
// chapters, the case study chapter, numbers, checklist) with editions as tabs (Base, Manufacturing…).
// On an edition tab a field you type in becomes that edition's own words ("Changed", Reset to
// Base); the rest follows Base. The case study chapter and numbers pick from approved proof. The reader renders live in
// the browser (lib/lp-ebook.ts readerHtml, the same function the published reader uses); Download PDF builds the PDF.
// One GET on open; autosave 1.5 s after the last edit sends only the blocks and editions that changed, with the rev
// (409 → "Someone else changed this ebook · Reload"). No polling.
import "@/app/pages-ebook.css";
import Link from "next/link";
import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Icon } from "@/components/icons";
import { Skel } from "@/components/ui";
import { BASE_EDITION, EBOOK_BLOCK_LABEL, FIELDS_OF, newEdition, BLOCK_FIELDS, blockFor, changedFields, readerHtml, type BlockFields, type Ebook, type EbookBlock, type EbookPatch, type Edition } from "@/lib/lp-ebook";
import type { ProofItem } from "@/lib/lp-proof";
import type { Brand } from "@/lib/lp-render";

type Use = { pageId: string; pageName: string; versionId: string; versionName: string; letter: string; color: string; editionId: string; fixed: boolean;
  /** An edition id or "base" when picked by hand; "" = picked by industry (`auto` is that pick). */
  pin: string; auto: string; assetSid: string; rev: number };
type Model = { ebook: Ebook; proof: ProofItem[]; brand: Brand; uses: Use[] };
const BASE_COLOR = "#8a8a99";
const PALETTE = ["#d97706", "#0e7490", "#7c3aed", "#db2777", "#16a34a", "#2563eb"];
const rid = (p: string) => `${p}_${Math.random().toString(36).slice(2, 8)}`;
const FIELD_LABEL: Record<(typeof BLOCK_FIELDS)[number], string> = { title: "Title", text: "Words", items: "List (one per line)", proofId: "Customer story", proofIds: "Numbers from" };

async function call<T>(path: string, method = "GET", body?: unknown): Promise<T> {
  const r = await fetch(path, { method, cache: "no-store", headers: body ? { "content-type": "application/json" } : undefined, body: body ? JSON.stringify(body) : undefined });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) { const e = new Error(j?.error ?? "That didn't work. Try again.") as Error & { code?: string; status?: number }; e.code = j?.code; e.status = r.status; throw e; }
  return j as T;
}

export function EbookEditor({ id }: { id: string }) {
  const [m, setM] = useState<Model | null>(null); const [err, setErr] = useState("");
  const [doc, setDoc] = useState<Ebook | null>(null); const [tab, setTab] = useState<string>(BASE_EDITION);
  const [save, setSave] = useState<"saved" | "saving" | "dirty" | "failed" | "stale">("saved");
  const [pop, setPop] = useState<null | "add" | "rmed" | { block: string }>(null); const [pinNote, setPinNote] = useState(""); const [pinBusy, setPinBusy] = useState("");
  const rev = useRef<number | undefined>(undefined); const docRef = useRef<Ebook | null>(null);
  const dirty = useRef(new Set<string>()); const timer = useRef<ReturnType<typeof setTimeout> | null>(null); const inFlight = useRef<Promise<void> | null>(null);

  const load = useCallback(() => {
    call<Model>(`/api/abm/lp/ebooks/${id}?editor=1`).then((x) => { setM(x); setDoc(x.ebook); docRef.current = x.ebook; rev.current = x.ebook.rev; dirty.current.clear(); setSave("saved"); setErr(""); })
      .catch((e) => setErr((e as Error).message));
  }, [id]);
  useEffect(load, [load]);

  // ---- saving: only what changed ----------------------------------------------------------------------------------------
  const flush = useCallback(async (): Promise<void> => {
    if (timer.current) { clearTimeout(timer.current); timer.current = null; }
    if (inFlight.current) await inFlight.current;
    const d = docRef.current; if (!d || !dirty.current.size) return;
    const keys = [...dirty.current]; dirty.current.clear();
    const p: EbookPatch = { rev: rev.current };
    for (const k of keys) {
      const [kind, a, b] = k.split("|") as [string, string, string?];
      if (kind === "meta") { p.title = d.title; p.subtitle = d.subtitle ?? ""; p.meta = d.meta ?? ""; }
      if (kind === "blocks") p.blocks = d.blocks;
      if (kind === "base") { const blk = d.blocks.find((x) => x.id === a); if (blk) (p.base ??= {})[a] = Object.fromEntries(BLOCK_FIELDS.map((f) => [f, blk[f] ?? (f === "items" || f === "proofIds" ? [] : "")])) as BlockFields; }
      if (kind === "edrm") (p.eds ??= {})[a] = null;
      if (kind === "ed" || kind === "edset") {
        const e = d.editions.find((x) => x.id === a); if (!e) continue;
        const ep = ((p.eds ??= {})[a] ??= {})!;
        if (kind === "edset") { ep.name = e.name; ep.industries = e.industries; ep.color = e.color ?? null; ep.versionIds = e.versionIds; }
        else (ep.blocks ??= {})[b!] = e.blocks[b!] ?? null;
      }
    }
    setSave("saving");
    const run = call<{ ebook: Ebook }>(`/api/abm/lp/ebooks/${id}`, "PATCH", p).then((r) => { rev.current = r.ebook.rev; setSave(dirty.current.size ? "dirty" : "saved"); })
      .catch((e: Error & { code?: string }) => { if (e.code === "stale") setSave("stale"); else { for (const k of keys) dirty.current.add(k); setSave("failed"); } });
    inFlight.current = run; await run; inFlight.current = null;
  }, [id]);
  const later = useCallback(() => { setSave("dirty"); if (timer.current) clearTimeout(timer.current); timer.current = setTimeout(() => { void flush(); }, 1500); }, [flush]);
  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); }, []);
  useEffect(() => { const f = () => { if (dirty.current.size) void flush(); }; window.addEventListener("pagehide", f); return () => window.removeEventListener("pagehide", f); }, [flush]);

  const change = useCallback((f: (d: Ebook) => Ebook, key: string) => {
    if (save === "stale") return;
    setDoc((cur) => { if (!cur) return cur; const n = f(cur); docRef.current = n; return n; });
    dirty.current.add(key); later();
  }, [later, save]);

  // ---- edits -------------------------------------------------------------------------------------------------------------
  const setField = (bid: string, field: keyof BlockFields, value: unknown) => {
    if (tab === BASE_EDITION) return change((d) => ({ ...d, blocks: d.blocks.map((b) => (b.id === bid ? { ...b, [field]: value } : b)) }), `base|${bid}`);
    change((d) => ({ ...d, editions: d.editions.map((e) => {
      if (e.id !== tab) return e;
      const base = d.blocks.find((b) => b.id === bid); const o = { ...(e.blocks[bid] ?? {}) } as Record<string, unknown>;
      const same = JSON.stringify(base?.[field] ?? (Array.isArray(value) ? [] : "")) === JSON.stringify(value);
      const empty = value === "" || value == null || (Array.isArray(value) && !value.length);
      if (same || empty) delete o[field]; else o[field] = value;
      const blocks = { ...e.blocks }; if (Object.keys(o).length) blocks[bid] = o as BlockFields; else delete blocks[bid];
      return { ...e, blocks };
    }) }), `ed|${tab}|${bid}`);
  };
  const reset = (bid: string) => change((d) => ({ ...d, editions: d.editions.map((e) => { if (e.id !== tab) return e; const blocks = { ...e.blocks }; delete blocks[bid]; return { ...e, blocks }; }) }), `ed|${tab}|${bid}`);
  const setEdition = (p: Partial<Edition>) => change((d) => ({ ...d, editions: d.editions.map((e) => (e.id === tab ? { ...e, ...p } : e)) }), `edset|${tab}`);
  /** A new edition, a copy of Base or of another edition (its changed blocks). */
  const addEdition = (o: { name: string; industries: string[]; from: string }) => {
    if (!doc) return;
    const id2 = rid("ed"); const src = doc.editions.find((x) => x.id === o.from);
    const color = PALETTE.find((c) => !doc.editions.some((x) => x.color === c)) ?? PALETTE[doc.editions.length % PALETTE.length]!;
    change((d) => ({ ...d, editions: [...d.editions, newEdition(d, { id: id2, name: o.name, industries: o.industries, from: o.from, color })] }), `edset|${id2}`);
    for (const bid of Object.keys(src?.blocks ?? {})) dirty.current.add(`ed|${id2}|${bid}`);
    setTab(id2); setPop(null);
  };
  const removeEdition = () => {
    const e = doc?.editions.find((x) => x.id === tab); if (!e) return;
    change((d) => ({ ...d, editions: d.editions.filter((x) => x.id !== tab) }), `edrm|${tab}`); setTab(BASE_EDITION); setPop(null);
  };
  const addChapter = () => change((d) => { const at = d.blocks.findIndex((b) => b.kind === "case"); const blocks = [...d.blocks]; blocks.splice(at < 0 ? blocks.length : at, 0, { id: rid("b"), kind: "chapter", title: "New chapter", text: "", items: [] }); return { ...d, blocks }; }, "blocks");
  const removeBlock = (bid: string) => { setPop(null); change((d) => ({ ...d, blocks: d.blocks.filter((b) => b.id !== bid), editions: d.editions.map((e) => { const blocks = { ...e.blocks }; delete blocks[bid]; return { ...e, blocks }; }) }), "blocks"); };
  /** Pin a page version to an edition (or back to the industry pick: null). Writes the version's own override on the page,
   *  the same path the page editor uses, with the page's rev. */
  const pinVersion = async (u: Use, to: string | null) => {
    const key = `${u.pageId}:${u.versionId}`; setPinBusy(key); setPinNote("");
    try {
      const r = await call<{ page: { rev: number } }>(`/api/abm/lp/pages/${u.pageId}/audience/${u.versionId}`, "PATCH", { overrides: { [u.assetSid]: { fields: { edition_id: to } } }, rev: u.rev });
      setM((cur) => cur && { ...cur, uses: cur.uses.map((x) => x.pageId !== u.pageId ? x : { ...x, rev: r.page.rev, ...(x.versionId === u.versionId ? { pin: to ?? "", fixed: !!to, editionId: to || x.auto } : {}) }) });
    } catch (e) { setPinNote((e as Error & { code?: string }).code === "stale" ? "Someone changed that page · Reload to pin" : (e as Error).message); }
    finally { setPinBusy(""); }
  };
  const move = (bid: string, dir: -1 | 1) => change((d) => { const i = d.blocks.findIndex((b) => b.id === bid); const j = i + dir; if (i < 1 || j < 1 || j >= d.blocks.length) return d; const blocks = [...d.blocks]; [blocks[i], blocks[j]] = [blocks[j]!, blocks[i]!]; return { ...d, blocks }; }, "blocks");

  // ---- preview --------------------------------------------------------------------------------------------------------------
  const shown = useDeferredValue(doc); const shownTab = useDeferredValue(tab);
  const html = useMemo(() => (shown && m ? readerHtml(shown, shownTab, m.brand, m.proof, { noPdf: true }) : ""), [shown, shownTab, m]);
  const openPdf = async () => { const w = window.open("", "_blank"); await flush(); if (w) w.location.href = `/api/abm/lp/ebooks/${id}/pdf?edition=${encodeURIComponent(tab)}`; };

  if (err) return <div className="ebe"><div className="small" style={{ color: "var(--er)" }}>{err}</div><Link className="btn small" href="/company/brand#proof"><Icon name="back" size={14} />Back to Proof</Link></div>;
  if (!m || !doc) return <div className="ebe"><Skel h={40} r={10} /><Skel h={520} r={12} /></div>;

  const ed = doc.editions.find((e) => e.id === tab) ?? null;
  const vc = ed?.color ?? BASE_COLOR;
  const nChanged = ed ? Object.keys(ed.blocks).filter((bid) => changedFields(doc, ed.id, bid).length).length : 0;
  const cases = m.proof.filter((p) => p.kind === "case");
  const statSrc = m.proof.filter((p) => (p.kind === "stat" || p.kind === "case") && p.stats.length);
  const saveText = { saved: "Saved", saving: "Saving…", dirty: "Not saved yet", failed: "Not saved", stale: "Someone else changed this ebook" }[save];
  let ch = 0;

  return (
    <div className="ebe" style={{ ["--vc" as string]: vc }}>
      <div className="e-top">
        <span className="e-crumb"><Link href="/company/brand#proof" className="row" style={{ gap: 4 }} onClick={(e) => { if (typeof document !== "undefined" && document.referrer.startsWith(location.origin) && history.length > 1) { e.preventDefault(); history.back(); } }}><Icon name="back" size={14} />Back</Link></span>
        <input className="e-ttl" aria-label="Ebook title" value={doc.title} onChange={(e) => change((d) => ({ ...d, title: e.target.value }), "meta")} />
        <span className={`e-save${save === "failed" || save === "stale" ? " e-bad" : ""}`}>{saveText}</span>
        {save === "failed" && <button className="btn small" onClick={() => void flush()}>Retry</button>}
        {save === "stale" && <button className="btn small" onClick={load}><Icon name="refresh" size={13} />Reload</button>}
        <span className="e-sp" />
        <button className="btn small" title="The PDF readers download, for this edition" onClick={() => void openPdf()}><Icon name="file" size={14} />Download PDF</button>
      </div>

      <div className="e-top">
        <div className="e-tabs" role="tablist" aria-label="Editions">
          {[{ id: BASE_EDITION, name: "Base", color: BASE_COLOR } as Pick<Edition, "id" | "name" | "color">, ...doc.editions].map((e) => {
            const n = e.id === BASE_EDITION ? 0 : Object.keys((e as Edition).blocks).length;
            return <button key={e.id} role="tab" aria-selected={tab === e.id} className={tab === e.id ? "e-on" : ""} onClick={() => setTab(e.id)} title={e.id === BASE_EDITION ? "The words every edition starts from" : `${n} blocks changed`}>
              <span className="e-lt" style={{ background: e.color ?? BASE_COLOR }}>{e.id === BASE_EDITION ? "B" : m.uses.find((u) => u.editionId === e.id && u.versionId !== "base")?.letter ?? e.name.charAt(0).toUpperCase()}</span>{e.name.replace(/ edition$/i, "")}{n ? <span className="e-n">{n}</span> : null}</button>;
          })}
          <span className="e-popat"><button className="e-add" onClick={() => setPop(pop === "add" ? null : "add")} aria-expanded={pop === "add"} title="A copy of Base for one audience; change only what differs"><Icon name="plus" size={13} />Add edition</button>
            {pop === "add" && <AddEdition doc={doc} onAdd={addEdition} onClose={() => setPop(null)} />}</span>
        </div>
      </div>

      <div className="e-strip">
        {ed ? <><b>Editing {ed.name}</b><span>· {nChanged} block{nChanged === 1 ? "" : "s"} changed · the rest follows Base</span></> : <><b>Editing Base</b><span>· editions follow these words unless they change them</span></>}
      </div>

      <Pins tab={tab} edName={ed?.name ?? "Base edition"} uses={m.uses} busy={pinBusy} note={pinNote} onPin={pinVersion} onReload={load} />

      {ed && <div className="e-set">
        <input className="input" aria-label="Edition name" value={ed.name} onChange={(e) => setEdition({ name: e.target.value })} style={{ width: 200 }} />
        <input className="input" aria-label="Industries" title="Page versions for these industries get this edition (comma between each)" placeholder="Industries, e.g. Manufacturing" value={ed.industries.join(", ")}
          onChange={(e) => setEdition({ industries: e.target.value.split(",").map((x) => x.trimStart()).filter((x, i, a) => x || i === a.length - 1) })} style={{ width: 260 }} />
        <input type="color" aria-label="Edition color" title="Cover color" value={ed.color ?? "#3b45e0"} onChange={(e) => setEdition({ color: e.target.value })} style={{ width: 36, height: 30, border: 0, background: "transparent", padding: 0 }} />
        <span className="e-popat"><button className="btn ghost small" onClick={() => setPop(pop === "rmed" ? null : "rmed")} aria-expanded={pop === "rmed"}>Remove edition</button>
          {pop === "rmed" && <Confirm title={`Remove the ${ed.name}?`} yes="Remove edition" onYes={removeEdition} onClose={() => setPop(null)}>
            {(() => { const by = m.uses.filter((u) => u.editionId === ed.id && u.versionId !== "base"); return by.length
              ? <>Used by {by.map((u) => `${u.versionName} on ${u.pageName}`).join(", ")}. They get Base (or their industry's edition) instead.</>
              : <>No page version uses it.</>; })()}
          </Confirm>}</span>
      </div>}

      <div className="e-body">
        <div className="e-blocks">
          {doc.blocks.map((b0, i) => {
            const b = blockFor(doc, tab, b0.id)!; const own = ed ? changedFields(doc, ed.id, b0.id) : [];
            const label = b0.kind === "chapter" ? `Chapter ${++ch}` : EBOOK_BLOCK_LABEL[b0.kind];
            return (
              <div key={b0.id} className={`e-blk${own.length ? " e-chg" : ""}`}>
                <div className="e-bh">
                  <span className="e-k">{label}</span>
                  {own.length > 0 && <span className="e-chgtag" title={`Changed: ${own.map((f) => FIELD_LABEL[f as keyof typeof FIELD_LABEL] ?? f).join(", ")}`}>Changed</span>}
                  <span className="e-sp" />
                  {own.length > 0 && <button className="btn ghost small" onClick={() => reset(b0.id)} title="Use Base's words here again"><Icon name="undo" size={12} />Reset to Base</button>}
                  {!ed && i > 0 && <>
                    <button className="btn ghost small" title="Move up" disabled={i < 2} onClick={() => move(b0.id, -1)}>↑</button>
                    <button className="btn ghost small" title="Move down" disabled={i >= doc.blocks.length - 1} onClick={() => move(b0.id, 1)}>↓</button>
                    <span className="e-popat"><button className="btn ghost small" title="Remove block" aria-label="Remove block" onClick={() => setPop(typeof pop === "object" && pop?.block === b0.id ? null : { block: b0.id })}><Icon name="x" size={12} /></button>
                      {typeof pop === "object" && pop?.block === b0.id && <Confirm right title={`Remove ${label.toLowerCase()}?`} yes="Remove block" onYes={() => removeBlock(b0.id)} onClose={() => setPop(null)}>It goes from Base and every edition.</Confirm>}</span>
                  </>}
                </div>
                {FIELDS_OF[b0.kind].map((f) => <Field key={f} block={b} base={b0} f={f} own={own.includes(f)} edition={!!ed} cases={cases} stats={statSrc} onChange={(v) => setField(b0.id, f, v)} />)}
              </div>
            );
          })}
          {!ed && <button className="btn small" style={{ justifySelf: "start" }} onClick={addChapter}><Icon name="plus" size={13} />Add chapter</button>}
        </div>
        <div className="e-prev">
          <div className="e-ph"><Icon name="eye" size={13} />What readers see · {ed ? ed.name : "Base edition"}</div>
          <iframe title="Reader preview" srcDoc={html} sandbox="" />
        </div>
      </div>
    </div>
  );
}

/** Which page versions hand out this edition: tick to pin one here, untick to let industry pick again. */
function Pins({ tab, edName, uses, busy, note, onPin, onReload }: { tab: string; edName: string; uses: Use[]; busy: string; note: string; onPin: (u: Use, to: string | null) => void; onReload: () => void }) {
  const vs = uses.filter((u) => u.versionId !== "base");
  const basePages = uses.filter((u) => u.versionId === "base" && u.editionId === tab);
  return (
    <div className="e-pins">
      <span className="e-pl" title="Page versions that hand out this edition after their form. Ticked by hand = pinned; Auto = picked by the version's industry">Used by</span>
      {basePages.map((u) => <span key={`${u.pageId}:base`} className="e-pin e-ro" title="The page's everyone-else version"><i style={{ background: u.color }} />Base · {u.pageName}</span>)}
      {vs.map((u) => {
        const on = u.editionId === tab; const key = `${u.pageId}:${u.versionId}`;
        // Untick: a hand pin goes back to the industry pick; if that pick is this edition too, pin Base instead.
        const off = u.pin && u.auto !== tab ? null : tab === BASE_EDITION ? undefined : BASE_EDITION;
        const why = on ? (u.pin ? `Pinned to the ${edName}. Untick to let its industry pick` : `Picked by its industry (Auto). Untick to give it the Base edition`) : `Tick to pin ${u.versionName} to the ${edName}`;
        return <label key={key} className={`e-pin${on ? " e-on" : ""}`} title={why}>
          <input type="checkbox" checked={on} disabled={busy === key || (on && off === undefined)} onChange={() => onPin(u, on ? (off ?? null) : tab)} />
          <i style={{ background: u.color }} />{u.versionName} · {u.pageName}{on && !u.pin && <span className="e-auto">Auto</span>}{busy === key && <span className="spin" />}
        </label>;
      })}
      {!vs.length && !basePages.length && <span className="dim">No page offers this ebook yet</span>}
      {note && <span className="e-warn">{note} {/Reload/.test(note) && <button className="btn ghost small" onClick={onReload}><Icon name="refresh" size={12} />Reload</button>}</span>}
    </div>
  );
}

/** "+ Add edition": its name, the industries it's for, and where it starts from. */
function AddEdition({ doc, onAdd, onClose }: { doc: Ebook; onAdd: (o: { name: string; industries: string[]; from: string }) => void; onClose: () => void }) {
  const [name, setName] = useState(""); const [ind, setInd] = useState(""); const [touched, setTouched] = useState(false); const [from, setFrom] = useState(BASE_EDITION);
  const industries = (touched ? ind : name.replace(/\s*edition$/i, "")).split(",").map((x) => x.trim()).filter(Boolean);
  const ok = name.trim().length > 1;
  const go = () => ok && onAdd({ name: name.trim(), industries, from });
  return (
    <Pop onClose={onClose} label="Add edition">
      <b className="e-pt">New edition</b>
      <label className="e-pf">Name<input className="input" autoFocus placeholder="e.g. Healthcare" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") go(); }} /></label>
      <label className="e-pf" title="Page versions for these industries get this edition unless one is pinned">For industries<input className="input" placeholder="Healthcare, Hospitals" value={touched ? ind : industries.join(", ")} onChange={(e) => { setTouched(true); setInd(e.target.value); }} /></label>
      <label className="e-pf">Start from<select className="input" value={from} onChange={(e) => setFrom(e.target.value)}>
        <option value={BASE_EDITION}>Base</option>{doc.editions.map((e) => <option key={e.id} value={e.id}>{e.name}</option>)}</select></label>
      <div className="e-pa"><button className="btn ghost small" onClick={onClose}>Cancel</button><button className="btn small primary" disabled={!ok} onClick={go}>Add edition</button></div>
    </Pop>
  );
}
function Confirm({ title, yes, children, right, onYes, onClose }: { title: string; yes: string; children: ReactNode; right?: boolean; onYes: () => void; onClose: () => void }) {
  return <Pop onClose={onClose} label={title} right={right}><b className="e-pt">{title}</b><div className="e-pb">{children}</div>
    <div className="e-pa"><button className="btn ghost small" onClick={onClose}>Cancel</button><button className="btn small danger" autoFocus onClick={onYes}>{yes}</button></div></Pop>;
}
/** A small popover under its button; closes on Escape or a click outside. */
function Pop({ children, label, right, onClose }: { children: ReactNode; label: string; right?: boolean; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const down = (e: MouseEvent) => { const at = ref.current?.parentElement; if (at && !at.contains(e.target as Node)) onClose(); };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    document.addEventListener("mousedown", down); document.addEventListener("keydown", key);
    return () => { document.removeEventListener("mousedown", down); document.removeEventListener("keydown", key); };
  }, [onClose]);
  return <div ref={ref} className={`e-pop${right ? " e-right" : ""}`} role="dialog" aria-label={label}>{children}</div>;
}

function Field({ block, base, f, own, edition, cases, stats, onChange }: { block: EbookBlock; base: EbookBlock; f: (typeof BLOCK_FIELDS)[number]; own: boolean; edition: boolean; cases: ProofItem[]; stats: ProofItem[]; onChange: (v: unknown) => void }) {
  const cls = `e-fld${own ? " e-own" : ""}`;
  const lb = <span className="e-lb">{FIELD_LABEL[f]}{own && <i title="This edition's own words" />}</span>;
  const ph = edition ? String((Array.isArray(base[f]) ? (base[f] as string[]).join("\n") : base[f]) ?? "") : undefined;
  if (f === "proofId") {
    const p = cases.find((x) => x.id === block.proofId);
    return <label className={cls}>{lb}
      <select className="input" value={block.proofId ?? ""} onChange={(e) => onChange(e.target.value || undefined)}>
        <option value="">None</option>{cases.map((c) => <option key={c.id} value={c.id}>{c.customer} · {c.title}</option>)}
      </select>
      {p ? <span className="e-proofline">{p.tags.industries.join(", ") || "Any industry"} · {p.stats.slice(0, 3).map((s) => `${s.value} ${s.label}`).join(" · ")}</span>
        : block.proofId ? <span className="e-warn">That story isn't approved: readers won't see it</span> : !cases.length ? <span className="e-proofline">Approve a case study in Proof to pick it here</span> : null}
    </label>;
  }
  if (f === "proofIds") {
    const on = new Set(block.proofIds ?? []);
    return <div className={cls}>{lb}<div className="e-picks">
      {stats.map((s) => <button key={s.id} type="button" className={`e-pick${on.has(s.id) ? " e-on" : ""}`} title={s.title} onClick={() => onChange(on.has(s.id) ? [...on].filter((x) => x !== s.id) : [...on, s.id])}><b>{s.stats[0]!.value}</b>{s.customer}</button>)}
      {!stats.length && <span className="e-proofline">Approve a stat in Proof to pick it here</span>}
    </div></div>;
  }
  if (f === "items") return <label className={cls}>{lb}<Lines value={block.items ?? []} placeholder={ph} onChange={onChange} /></label>;
  const v = String(block[f] ?? "");
  return <label className={cls}>{lb}{f === "text"
    ? <textarea className="input" rows={Math.min(8, Math.max(3, Math.ceil(v.length / 70)))} value={v} placeholder={ph} onChange={(e) => onChange(e.target.value)} />
    : <input className="input" value={v} placeholder={ph} onChange={(e) => onChange(e.target.value)} />}</label>;
}
/** One item per line; keeps what's typed (blank lines while typing) and sends the non-empty lines. */
function Lines({ value, placeholder, onChange }: { value: string[]; placeholder?: string; onChange: (v: string[]) => void }) {
  const [t, setT] = useState(value.join("\n"));
  const parse = (s: string) => s.split("\n").map((x) => x.trim()).filter(Boolean);
  useEffect(() => { if (JSON.stringify(parse(t)) !== JSON.stringify(value)) setT(value.join("\n")); }, [value]); // eslint-disable-line react-hooks/exhaustive-deps
  return <textarea className="input" rows={Math.min(8, Math.max(3, value.length + 1))} value={t} placeholder={placeholder} onChange={(e) => { setT(e.target.value); onChange(parse(e.target.value)); }} />;
}
