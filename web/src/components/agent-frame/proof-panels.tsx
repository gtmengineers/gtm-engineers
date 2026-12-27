"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Company › Proof and one ebook, as real panels (they showed the old /company/proof and /pages/ebooks/<id> screens
// whole until 22 Dec: "the right-side UI … is also on the old format"). Same calls as components/proof-library.tsx and
// components/ebook-editor.tsx: GET/POST /api/abm/proof, PATCH/DELETE /api/abm/proof/<id>; GET/PATCH
// /api/abm/lp/ebooks/<id> (autosave 1.5 s after the last edit, only what changed, with the rev; 409 → Reload), its
// /pdf, and a page version's pin (PATCH /api/abm/lp/pages/<id>/audience/<vid>). The look is LinkedIn's set-up.
import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { PROOF_KINDS, PROOF_KIND_LABEL, SIZES, STAGES, approvalProblem, type ProofItem, type ProofKind } from "@/lib/lp-proof";
import { BASE_EDITION, BLOCK_FIELDS, EBOOK_BLOCK_LABEL, FIELDS_OF, blockFor, changedFields, newEdition, readerHtml, type BlockFields, type Ebook, type EbookBlock, type EbookPatch, type Edition } from "@/lib/lp-ebook";
import type { Brand } from "@/lib/lp-render";
import { Group, PanelTitle, Primary, Row } from "@/app/agent/linkedin/_shared/panels";
import { Line, Warn } from "@/app/agent/linkedin/_shared/cards";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { Skeleton, Toggle } from "./ui";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const pill = (on: boolean) => cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border disabled:cursor-default disabled:opacity-50", on ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-secondary-default");
const Field = ({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) => (
  <label className="flex flex-col gap-1.5 px-1" title={tx(hint ?? "")}><span className="text-body-2-medium text-text-secondary">{tx(label)}</span>{children}</label>
);

async function api<T = Record<string, unknown>>(path: string, method = "GET", body?: unknown): Promise<T> {
  const r = await fetch(path, { method, headers: body ? { "content-type": "application/json" } : undefined, body: body ? JSON.stringify(body) : undefined, cache: "no-store" });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) { const e = new Error(j?.error ?? t("That didn't work. Try again.")) as Error & { code?: string }; e.code = j?.code; throw e; }
  return j as T;
}

/* ================================================================ Proof library */

type Book = { id: string; title: string; editions: { id: string; name: string; industries: string[] }[] };
type Draft = Partial<ProofItem> & { kind: ProofKind; tags: ProofItem["tags"]; stats: ProofItem["stats"] };
const EMPTY = (kind: ProofKind = "case"): Draft => ({ kind, customer: "", title: "", stats: [], tags: { industries: [], personas: [], sizes: [], stages: [] }, approved: false });
const KIND_PLURAL: Record<ProofKind, string> = { case: msg("Case studies"), logo: msg("Logos"), quote: msg("Quotes"), stat: msg("Stats"), asset: msg("Ebooks") };

export function ProofPanel() {
  const [items, setItems] = useState<ProofItem[] | null>(null); const [books, setBooks] = useState<Book[]>([]);
  const [err, setErr] = useState(""); const [kind, setKind] = useState<ProofKind | "all">("all"); const [ind, setInd] = useState("");
  const [open, setOpen] = useState<Draft | null>(null); const [note, setNote] = useState(""); const [link, setLink] = useState(""); const [busy, setBusy] = useState("");
  useEffect(() => { api<{ items: ProofItem[]; ebooks?: Book[] }>("/api/abm/proof").then((j) => { setItems(j.items); setBooks(j.ebooks ?? []); }).catch((e) => { setErr((e as Error).message); setItems([]); }); }, []);
  const industries = useMemo(() => [...new Set((items ?? []).flatMap((p) => p.tags.industries))].sort(), [items]);
  const shown = (items ?? []).filter((p) => (kind === "all" || p.kind === kind) && (!ind || p.tags.industries.includes(ind)))
    .sort((a, b) => PROOF_KINDS.indexOf(a.kind) - PROOF_KINDS.indexOf(b.kind) || Number(b.approved) - Number(a.approved) || (a.customer || a.title).localeCompare(b.customer || b.title));
  const count = (k: ProofKind) => (items ?? []).filter((p) => p.kind === k).length;
  const bring = async (from: "site" | "brain" | "link") => {
    setBusy(from); setNote("");
    try {
      const j = await api<{ items: ProofItem[]; skipped?: number }>("/api/abm/proof", "POST", { import: from, ...(from === "link" ? { url: link } : {}) });
      setItems((cur) => [...j.items, ...(cur ?? [])]); if (from === "link") setLink("");
      setNote(j.items.length ? t("Added {value1} · check each one and approve it", { value1: j.items.length }) : j.skipped ? t("Already in the library") : t("Nothing new found"));
      if (j.items.length === 1) setOpen({ ...j.items[0]! });
    } catch (e) { setNote((e as Error).message); }
    setBusy("");
  };
  if (open) return <ProofEditor d={open} books={books} onClose={() => setOpen(null)}
    onSaved={(p) => { setItems((cur) => (cur ?? []).some((x) => x.id === p.id) ? cur!.map((x) => (x.id === p.id ? p : x)) : [p, ...(cur ?? [])]); setOpen(null); }}
    onDeleted={(id) => { setItems((c) => (c ?? []).filter((x) => x.id !== id)); setOpen(null); }} />;
  const approved = (items ?? []).filter((p) => p.approved).length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Proof library")} sub={items ? tn(items.length, "{count} item · {approved} approved · pages use approved items only", "{count} items · {approved} approved · pages use approved items only", { approved: approved }) : undefined}
        right={<Primary label={t("Add proof")} onClick={() => setOpen(EMPTY(kind === "all" ? "case" : kind))} />} />
      <div className="flex flex-wrap items-center gap-1 px-1">
        <button type="button" aria-pressed={kind === "all"} onClick={() => setKind("all")} className={pill(kind === "all")}>{t("All {value1}", { value1: items?.length ?? "" })}</button>
        {PROOF_KINDS.map((k) => <button key={k} type="button" aria-pressed={kind === k} disabled={!!items && !count(k)} onClick={() => setKind(k)} className={pill(kind === k)}>{tx(KIND_PLURAL[k])} {items ? count(k) : ""}</button>)}
        {industries.length > 0 && <select aria-label={t("Industry")} value={ind} onChange={(e) => setInd(e.target.value)} className={cx(input, "ms-auto w-auto py-1.5")}><option value="">{t("All industries")}</option>{industries.map((x) => <option key={x}>{tx(x)}</option>)}</select>}
      </div>
      {err && <Warn>{tx(err)}</Warn>}
      {!items ? <Skeleton rows={4} /> : (
        <Group>
          {!shown.length && <Row label={items.length ? t("Nothing matches") : t("No proof yet")} sub={items.length ? undefined : t("Bring it in below, or add one")} />}
          {shown.map((p) => {
            const book = books.find((b) => b.id === p.assetId); const problem = p.approved ? null : approvalProblem(p);
            const sub = [PROOF_KIND_LABEL[p.kind], p.kind === "asset" && book ? `${book.editions.length + 1} editions` : "", p.kind === "quote" && p.quote ? `“${p.quote.slice(0, 60)}${p.quote.length > 60 ? "…" : ""}”` : "",
              ...(p.kind === "case" || p.kind === "stat" ? p.stats.slice(0, p.kind === "stat" ? 1 : 2).map((s) => `${s.value} ${s.label}`) : []), p.tags.industries.slice(0, 2).join(", ")].filter(Boolean).join(" · ");
            return <Row key={p.id} label={p.kind === "case" ? `${p.customer ? `${p.customer}: ` : ""}${p.title}` : p.customer || p.title} sub={sub} onClick={() => setOpen({ ...p })}
              value={<span className={p.approved ? "text-text-secondary" : "text-text-tertiary"} title={problem ?? undefined}>{p.approved ? t("Approved") : problem ? t("Needs a source") : t("Not approved")}</span>} />;
          })}
        </Group>
      )}
      <Group title={t("Bring in")}>
        <Row label={t("From your site")} sub={t("Customer results found when we read it")} value={<Primary label={t("Import from site")} busy={busy === "site"} variant="ghost" disabled={!!busy} onClick={() => void bring("site")} />} />
        <Row label={t("From Brain")} sub={t("Customer results you added there")} value={<Primary label={t("Import from Brain")} busy={busy === "brain"} variant="ghost" disabled={!!busy} onClick={() => void bring("brain")} />} />
        <Row label={<input aria-label={t("Customer story link")} placeholder={t("Customer story link")} value={link} onChange={(e) => setLink(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && link.trim()) void bring("link"); }} className={cx(input, "py-1.5")} />}
          value={<Primary label={t("Read story")} busy={busy === "link"} variant="ghost" disabled={!!busy || !link.trim()} onClick={() => void bring("link")} />} />
      </Group>
      {note && <Line>{note}</Line>}
    </div>
  );
}

const list = (s: string) => s.split(",").map((x) => x.trim()).filter(Boolean);
function ProofEditor({ d: d0, books, onClose, onSaved, onDeleted }: { d: Draft; books: Book[]; onClose: () => void; onSaved: (p: ProofItem) => void; onDeleted: (id: string) => void }) {
  const { openArtifact } = useFrame();
  const [d, setD] = useState<Draft>(d0); const [err, setErr] = useState(""); const [saving, setSaving] = useState(false);
  const [inds, setInds] = useState(d0.tags.industries.join(", ")); const [pers, setPers] = useState(d0.tags.personas.join(", "));
  const set = (p: Partial<Draft>) => setD((x) => ({ ...x, ...p }));
  const problem = approvalProblem({ ...EMPTY(), ...d, title: d.title ?? "", customer: d.customer ?? "" } as ProofItem);
  const book = books.find((b) => b.id === d.assetId);
  const save = async () => {
    setSaving(true); setErr("");
    const body = { ...d, tags: { ...d.tags, industries: list(inds), personas: list(pers) } };
    try { const j = d.id ? await api<{ item: ProofItem }>(`/api/abm/proof/${d.id}`, "PATCH", body) : await api<{ item: ProofItem }>("/api/abm/proof", "POST", body); onSaved(j.item); }
    catch (e) { setErr((e as Error).message); setSaving(false); }
  };
  const remove = async () => { if (!d.id) return onClose(); try { await api(`/api/abm/proof/${d.id}`, "DELETE"); onDeleted(d.id); } catch (e) { setErr((e as Error).message); } };
  const f = (k: keyof ProofItem, label: string, o: { ph?: string; long?: boolean; hint?: string } = {}) => (
    <Field label={tx(label)} hint={o.hint}>{o.long
      ? <AutoTextarea aria-label={tx(label)} value={String(d[k] ?? "")} placeholder={o.ph} onChange={(e) => set({ [k]: e.target.value } as Partial<Draft>)} className={cx(input, "min-h-20 resize-none")} />
      : <input aria-label={tx(label)} value={String(d[k] ?? "")} placeholder={o.ph} onChange={(e) => set({ [k]: e.target.value } as Partial<Draft>)} className={input} />}</Field>
  );
  const chips = (label: string, opts: readonly { key: string; label: string }[], val: string[], on: (v: string[]) => void) => (
    <div className="flex flex-col gap-1.5 px-1"><span className="text-body-2-medium text-text-secondary">{tx(label)}</span>
      <div className="flex flex-wrap gap-1">{opts.map((o) => { const has = val.includes(o.key); return <button key={o.key} type="button" aria-pressed={has} onClick={() => on(has ? val.filter((x) => x !== o.key) : [...val, o.key])} className={pill(has)}>{o.label}</button>; })}</div></div>
  );
  const max = d.kind === "stat" ? 1 : 4;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={d.id ? d.customer || d.title || t("Proof") : t("Add proof")} sub={d.id ? PROOF_KIND_LABEL[d.kind] : undefined}
        right={<span className="flex flex-wrap gap-2"><Primary label={t("Save proof")} busy={saving} disabled={saving} onClick={() => void save()} /><Primary label={t("Back")} variant="ghost" onClick={onClose} /></span>} />
      <div className="flex flex-wrap gap-1 px-1">{PROOF_KINDS.map((k) => <button key={k} type="button" aria-pressed={d.kind === k} onClick={() => set({ kind: k })} className={pill(d.kind === k)}>{tx(PROOF_KIND_LABEL[k])}</button>)}</div>
      {d.kind !== "asset" && <div className="grid grid-cols-1 gap-3 @md:grid-cols-2">{f("customer", t("Customer"), { ph: t("Customer name") })}{f("domain", t("Website"), { ph: "customer.com", hint: t("Shows their logo") })}</div>}
      {f("title", d.kind === "case" ? t("Headline") : d.kind === "asset" ? t("Title") : t("Short label"), { ph: d.kind === "case" ? t("What changed for them, with a number") : "" })}
      {(d.kind === "case" || d.kind === "stat") && <div className="flex flex-col gap-1.5 px-1">
        <span className="text-body-2-medium text-text-secondary">{d.kind === "stat" ? t("The number") : t("Numbers (3–4)")}</span>
        {[...d.stats, ...(d.stats.length < max ? [{ value: "", label: "" }] : [])].map((s, i) => (
          <div key={i} className="flex gap-2">
            <input aria-label={t("Number")} placeholder="41%" value={s.value} onChange={(e) => { const st = [...d.stats]; st[i] = { ...s, value: e.target.value }; set({ stats: st }); }} className={cx(input, "w-28")} />
            <input aria-label={t("What it means")} placeholder={t("What it means")} value={s.label} onChange={(e) => { const st = [...d.stats]; st[i] = { ...s, label: e.target.value }; set({ stats: st }); }} className={input} />
            {i < d.stats.length && <Primary label={t("Remove")} variant="ghost" onClick={() => set({ stats: d.stats.filter((_, j) => j !== i) })} />}
          </div>))}
      </div>}
      {d.kind === "case" && f("story", t("Story"), { long: true, ph: t("What they had before, what changed, how fast") })}
      {(d.kind === "case" || d.kind === "quote") && <>{f("quote", t("Quote"), { long: true })}<div className="grid grid-cols-1 gap-3 @md:grid-cols-2">{f("person", t("Who said it"), { ph: t("Their name") })}{f("role", t("Their role"), { ph: t("Their title") })}</div></>}
      {d.kind !== "asset" && <div className="grid grid-cols-1 gap-3 @md:grid-cols-2">{f("logo", t("Logo link"), { ph: "https://…" })}{f("photo", t("Photo link"), { ph: "https://…" })}</div>}
      {d.kind === "asset" && <Field label={t("Ebook")}><select aria-label={t("Ebook")} value={d.assetId ?? ""} onChange={(e) => set({ assetId: e.target.value || undefined })} className={input}><option value="">{t("None")}</option>{books.map((b) => <option key={b.id} value={b.id}>{b.title}</option>)}</select></Field>}
      {book && <Group title={t("Ebook")}>
        <Row label={book.title} sub={["Base", ...book.editions.map((e) => e.name.replace(/ edition$/i, ""))].join(" · ")} value={<Primary label={t("Edit ebook")} variant="ghost" onClick={() => openArtifact(`ebook:${book.id}`, { expand: true })} />} />
        {[{ id: "base", name: msg("Base edition") }, ...book.editions].map((e) => <Row key={e.id} label={e.name} value={<Primary label={t("Preview")} variant="ghost" href={`/api/abm/lp/ebooks/${book.id}/preview?edition=${e.id}`} />} />)}
      </Group>}
      <Field label={t("Industries")} hint={t("Comma between each")}><input aria-label={t("Industries")} value={inds} placeholder={t("Industries, comma between each")} onChange={(e) => setInds(e.target.value)} className={input} /></Field>
      <Field label={t("Personas")} hint={t("Comma between each")}><input aria-label={t("Personas")} value={pers} placeholder={t("Roles, comma between each")} onChange={(e) => setPers(e.target.value)} className={input} /></Field>
      {chips(t("Company size"), SIZES, d.tags.sizes, (v) => set({ tags: { ...d.tags, sizes: v } }))}
      {chips(t("Stage"), STAGES, d.tags.stages, (v) => set({ tags: { ...d.tags, stages: v } }))}
      {f("source", t("Source link"), { ph: "https://…", hint: t("Needed to approve: where this is published") })}
      <Group>
        <Row label={t("Approved for pages")} sub={problem && !d.approved ? problem : t("Pages may use it")} value={<Toggle label={t("Approved for pages")} on={!!d.approved} disabled={!!problem && !d.approved} onChange={(v) => set({ approved: v })} />} />
        {d.source && <Row label={t("Where it's from")} sub={d.source} value={<Primary label={t("Open source")} variant="ghost" href={d.source} />} />}
        {d.id && <Row label={t("Remove from library")} value={<ConfirmButton label={t("Remove from library")} question={t("Remove it from the library?")} onConfirm={() => void remove()} />} />}
      </Group>
      {err && <Warn>{tx(err)}</Warn>}
    </div>
  );
}

/* ================================================================ One ebook: blocks, editions, which pages hand it out */

type Use = { pageId: string; pageName: string; versionId: string; versionName: string; letter: string; color: string; editionId: string; fixed: boolean; pin: string; auto: string; assetSid: string; rev: number };
type Model = { ebook: Ebook; proof: ProofItem[]; brand: Brand; uses: Use[] };
const PALETTE = ["#d97706", "#0e7490", "#7c3aed", "#db2777", "#16a34a", "#2563eb"];
const rid = (p: string) => `${p}_${Math.random().toString(36).slice(2, 8)}`;
const FIELD_LABEL: Record<(typeof BLOCK_FIELDS)[number], string> = { title: msg("Title"), text: msg("Words"), items: msg("List (one per line)"), proofId: msg("Customer story"), proofIds: msg("Numbers from") };

export function EbookPanel({ id }: { id: string }) {
  const { openArtifact } = useFrame();
  const [m, setM] = useState<Model | null>(null); const [err, setErr] = useState("");
  const [doc, setDoc] = useState<Ebook | null>(null); const [tab, setTab] = useState<string>(BASE_EDITION); const [view, setView] = useState<"write" | "preview">("write");
  const [save, setSave] = useState<"saved" | "saving" | "dirty" | "failed" | "stale">("saved");
  const [adding, setAdding] = useState(false); const [pinNote, setPinNote] = useState(""); const [pinBusy, setPinBusy] = useState("");
  const rev = useRef<number | undefined>(undefined); const docRef = useRef<Ebook | null>(null);
  const dirty = useRef(new Set<string>()); const timer = useRef<ReturnType<typeof setTimeout> | null>(null); const inFlight = useRef<Promise<void> | null>(null);

  const load = useCallback(() => {
    api<Model>(`/api/abm/lp/ebooks/${id}?editor=1`).then((x) => { setM(x); setDoc(x.ebook); docRef.current = x.ebook; rev.current = (x.ebook as Ebook & { rev?: number }).rev; dirty.current.clear(); setSave("saved"); setErr(""); })
      .catch((e) => setErr((e as Error).message));
  }, [id]);
  useEffect(load, [load]);

  // Saving: only what changed, with the rev (same patch shape as the old editor).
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
    const run = api<{ ebook: Ebook & { rev?: number } }>(`/api/abm/lp/ebooks/${id}`, "PATCH", p).then((r) => { rev.current = r.ebook.rev; setSave(dirty.current.size ? "dirty" : "saved"); })
      .catch((e: Error & { code?: string }) => { if (e.code === "stale") setSave("stale"); else { for (const k of keys) dirty.current.add(k); setSave("failed"); } });
    inFlight.current = run; await run; inFlight.current = null;
  }, [id]);
  const later = useCallback(() => { setSave("dirty"); if (timer.current) clearTimeout(timer.current); timer.current = setTimeout(() => { void flush(); }, 1500); }, [flush]);
  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); if (dirty.current.size) void flush(); }, [flush]);
  useEffect(() => { const f = () => { if (dirty.current.size) void flush(); }; window.addEventListener("pagehide", f); return () => window.removeEventListener("pagehide", f); }, [flush]);

  const change = useCallback((f: (d: Ebook) => Ebook, key: string) => {
    if (save === "stale") return;
    setDoc((cur) => { if (!cur) return cur; const n = f(cur); docRef.current = n; return n; });
    dirty.current.add(key); later();
  }, [later, save]);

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
  const addEdition = (o: { name: string; industries: string[]; from: string }) => {
    if (!doc) return;
    const id2 = rid("ed"); const src = doc.editions.find((x) => x.id === o.from);
    const color = PALETTE.find((c) => !doc.editions.some((x) => x.color === c)) ?? PALETTE[doc.editions.length % PALETTE.length]!;
    change((d) => ({ ...d, editions: [...d.editions, newEdition(d, { id: id2, name: o.name, industries: o.industries, from: o.from, color })] }), `edset|${id2}`);
    for (const bid of Object.keys(src?.blocks ?? {})) dirty.current.add(`ed|${id2}|${bid}`);
    setTab(id2); setAdding(false);
  };
  const removeEdition = () => {
    const e = doc?.editions.find((x) => x.id === tab); if (!e || !m) return;
    change((d) => ({ ...d, editions: d.editions.filter((x) => x.id !== tab) }), `edrm|${tab}`); setTab(BASE_EDITION);
  };
  const editionQuestion = (e: { id: string; name: string }) => {
    const by = m?.uses.filter((u) => u.editionId === e.id && u.versionId !== "base") ?? [];
    return by.length ? tn(by.length, "Remove the {edition}? {count} page gets Base instead.", "Remove the {edition}? {count} pages get Base instead.", { edition: e.name }) : t("Remove the {edition}?", { edition: e.name });
  };
  const addChapter = () => change((d) => { const at = d.blocks.findIndex((b) => b.kind === "case"); const blocks = [...d.blocks]; blocks.splice(at < 0 ? blocks.length : at, 0, { id: rid("b"), kind: "chapter", title: t("New chapter"), text: "", items: [] }); return { ...d, blocks }; }, "blocks");
  const removeBlock = (bid: string) => { change((d) => ({ ...d, blocks: d.blocks.filter((b) => b.id !== bid), editions: d.editions.map((e) => { const blocks = { ...e.blocks }; delete blocks[bid]; return { ...e, blocks }; }) }), "blocks"); };
  const move = (bid: string, dir: -1 | 1) => change((d) => { const i = d.blocks.findIndex((b) => b.id === bid); const j = i + dir; if (i < 1 || j < 1 || j >= d.blocks.length) return d; const blocks = [...d.blocks]; [blocks[i], blocks[j]] = [blocks[j]!, blocks[i]!]; return { ...d, blocks }; }, "blocks");
  const pinVersion = async (u: Use, to: string | null) => {
    const key = `${u.pageId}:${u.versionId}`; setPinBusy(key); setPinNote("");
    try {
      const r = await api<{ page: { rev: number } }>(`/api/abm/lp/pages/${u.pageId}/audience/${u.versionId}`, "PATCH", { overrides: { [u.assetSid]: { fields: { edition_id: to } } }, rev: u.rev });
      setM((cur) => cur && { ...cur, uses: cur.uses.map((x) => x.pageId !== u.pageId ? x : { ...x, rev: r.page.rev, ...(x.versionId === u.versionId ? { pin: to ?? "", fixed: !!to, editionId: to || x.auto } : {}) }) });
    } catch (e) { setPinNote((e as Error & { code?: string }).code === "stale" ? t("Someone changed that page · reload to pin") : (e as Error).message); }
    finally { setPinBusy(""); }
  };
  const shown = useDeferredValue(doc); const shownTab = useDeferredValue(tab);
  const html = useMemo(() => (view === "preview" && shown && m ? readerHtml(shown, shownTab, m.brand, m.proof, { noPdf: true }) : ""), [view, shown, shownTab, m]);
  const openPdf = async () => { const w = window.open("", "_blank"); await flush(); if (w) w.location.href = `/api/abm/lp/ebooks/${id}/pdf?edition=${encodeURIComponent(tab)}`; };

  if (err) return <div className="flex flex-col gap-3"><Warn>{tx(err)}</Warn><div><Primary label={t("Open the proof library")} variant="secondary" onClick={() => openArtifact("proof")} /></div></div>;
  if (!m || !doc) return <Skeleton rows={5} />;

  const ed = doc.editions.find((e) => e.id === tab) ?? null;
  const nChanged = ed ? Object.keys(ed.blocks).filter((bid) => changedFields(doc, ed.id, bid).length).length : 0;
  const cases = m.proof.filter((p) => p.kind === "case");
  const statSrc = m.proof.filter((p) => (p.kind === "stat" || p.kind === "case") && p.stats.length);
  const saveText = { saved: t("Saved"), saving: t("Saving…"), dirty: t("Not saved yet"), failed: t("Not saved"), stale: t("Someone else changed this ebook") }[save];
  const vs = m.uses.filter((u) => u.versionId !== "base"); const basePages = m.uses.filter((u) => u.versionId === "base" && u.editionId === tab);
  let ch = 0;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={doc.title || t("Ebook")} sub={<span className="flex flex-wrap items-center gap-2">{tx(saveText)}{save === "failed" && <Primary label={t("Save again")} variant="ghost" onClick={() => void flush()} />}{save === "stale" && <Primary label={t("Reload")} variant="ghost" onClick={load} />}</span>}
        right={<Primary label={t("Download PDF")} variant="secondary" title={t("The PDF readers download, for this edition")} onClick={() => void openPdf()} />} />
      <Field label={t("Title")}><input aria-label={t("Ebook title")} value={doc.title} onChange={(e) => change((d) => ({ ...d, title: e.target.value }), "meta")} className={input} /></Field>

      <div className="flex flex-wrap items-center gap-1 px-1" role="group" aria-label={t("Editions")}>
        {[{ id: BASE_EDITION, name: "Base" }, ...doc.editions].map((e) => {
          const n = e.id === BASE_EDITION ? 0 : Object.keys((e as Edition).blocks).length;
          return <button key={e.id} type="button" aria-pressed={tab === e.id} onClick={() => setTab(e.id)} className={pill(tab === e.id)} title={e.id === BASE_EDITION ? t("The words every edition starts from") : tn(n, "{count} block changed", "{count} blocks changed")}>{e.name.replace(/ edition$/i, "")}{n ? <span className="ms-1 text-text-tertiary tabular-nums">{n}</span> : null}</button>;
        })}
        <Primary label={t("Add edition")} variant="ghost" title={t("A copy of Base for one audience; change only what differs")} onClick={() => setAdding(!adding)} />
        <span className="flex-1" />
        <button type="button" aria-pressed={view === "write"} onClick={() => setView("write")} className={pill(view === "write")}>{t("Write")}</button>
        <button type="button" aria-pressed={view === "preview"} onClick={() => setView("preview")} className={pill(view === "preview")}>{t("Preview")}</button>
      </div>
      {adding && <AddEdition doc={doc} onAdd={addEdition} onClose={() => setAdding(false)} />}
      <Line>{ed ? tn(nChanged, "Editing {edition} · {count} block changed · the rest follows Base", "Editing {edition} · {count} blocks changed · the rest follows Base", { edition: ed.name }) : t("Editing Base · editions follow these words unless they change them")}</Line>

      {ed && <Group title={t("This edition")} action={<ConfirmButton label={t("Remove edition")} question={editionQuestion(ed)} onConfirm={removeEdition} />}>
        <Row label={t("Name")} value={<input aria-label={t("Edition name")} value={ed.name} onChange={(e) => setEdition({ name: e.target.value })} className={cx(input, "w-56 py-1.5")} />} />
        <Row label={t("For industries")} sub={t("Page versions for these get this edition")} value={<input aria-label={t("Industries")} placeholder={t("Industries")} value={ed.industries.join(", ")} onChange={(e) => setEdition({ industries: e.target.value.split(",").map((x) => x.trimStart()).filter((x, i, a) => x || i === a.length - 1) })} className={cx(input, "w-56 py-1.5")} />} />
        <Row label={t("Cover color")} value={<input type="color" aria-label={t("Edition color")} value={ed.color ?? "#3b45e0"} onChange={(e) => setEdition({ color: e.target.value })} className="h-8 w-10 cursor-pointer border-0 bg-transparent p-0" />} />
      </Group>}

      <Group title={t("Used by")}>
        {basePages.map((u) => <Row key={`${u.pageId}:base`} label={t("Base · {value1}", { value1: u.pageName })} sub={t("The page's everyone-else version")} />)}
        {vs.map((u) => {
          const on = u.editionId === tab; const key = `${u.pageId}:${u.versionId}`;
          const off = u.pin && u.auto !== tab ? null : tab === BASE_EDITION ? undefined : BASE_EDITION;
          return <Row key={key} label={`${u.versionName} · ${u.pageName}`} sub={on ? (u.pin ? t("Pinned here") : t("Picked by its industry")) : undefined}
            value={<Toggle label={t("Pin {value1} to this edition", { value1: u.versionName })} on={on} disabled={pinBusy === key || (on && off === undefined)} onChange={() => void pinVersion(u, on ? (off ?? null) : tab)} />} />;
        })}
        {!vs.length && !basePages.length && <Row label={t("No page offers this ebook yet")} />}
      </Group>
      {pinNote && <Warn>{tx(pinNote)} {/reload/.test(pinNote) && <button type="button" className="cursor-pointer underline" onClick={load}>{t("Reload")}</button>}</Warn>}

      {view === "preview" ? (
        <iframe title={t("Reader preview")} srcDoc={html} sandbox="" className="h-[70vh] min-h-[28rem] w-full rounded-2xl border-0 bg-white ring-1 ring-separator-border" />
      ) : <>
        {doc.blocks.map((b0, i) => {
          const b = blockFor(doc, tab, b0.id)!; const own = ed ? changedFields(doc, ed.id, b0.id) : [];
          const label = b0.kind === "chapter" ? t("Chapter {value1}", { value1: ++ch }) : EBOOK_BLOCK_LABEL[b0.kind];
          return (
            <Group key={b0.id} title={<span className="flex items-center gap-2">{tx(label)}{own.length > 0 && <span className="text-text-tertiary">{t("· changed")}</span>}</span>}
              action={<span className="flex gap-1">
                {own.length > 0 && <Primary label={t("Reset to Base")} variant="ghost" onClick={() => reset(b0.id)} />}
                {!ed && i > 0 && <><Primary label={t("Move up")} variant="ghost" disabled={i < 2} onClick={() => move(b0.id, -1)} /><Primary label={t("Move down")} variant="ghost" disabled={i >= doc.blocks.length - 1} onClick={() => move(b0.id, 1)} /><ConfirmButton label={t("Remove {value1}", { value1: label.toLowerCase() })} question={t("Remove {value1} from Base and every edition?", { value1: label.toLowerCase() })} onConfirm={() => removeBlock(b0.id)} /></>}
              </span>}>
              <div className="flex flex-col gap-3 py-3 pe-3">
                {FIELDS_OF[b0.kind].map((f) => <BlockField key={f} block={b} base={b0} f={f} own={own.includes(f)} edition={!!ed} cases={cases} stats={statSrc} onChange={(v) => setField(b0.id, f, v)} />)}
              </div>
            </Group>
          );
        })}
        {!ed && <div className="px-1"><Primary label={t("Add chapter")} variant="secondary" onClick={addChapter} /></div>}
      </>}
    </div>
  );
}

function AddEdition({ doc, onAdd, onClose }: { doc: Ebook; onAdd: (o: { name: string; industries: string[]; from: string }) => void; onClose: () => void }) {
  const [name, setName] = useState(""); const [ind, setInd] = useState(""); const [touched, setTouched] = useState(false); const [from, setFrom] = useState(BASE_EDITION);
  const industries = (touched ? ind : name.replace(/\s*edition$/i, "")).split(",").map((x) => x.trim()).filter(Boolean);
  const ok = name.trim().length > 1;
  const go = () => ok && onAdd({ name: name.trim(), industries, from });
  return (
    <Group title={t("New edition")} action={<span className="flex gap-1"><Primary label={t("Add edition")} disabled={!ok} onClick={go} /><Primary label={t("Cancel")} variant="ghost" onClick={onClose} /></span>}>
      <Row label={t("Name")} value={<input autoFocus aria-label={t("Edition name")} placeholder={t("Audience name")} value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") go(); }} className={cx(input, "w-56 py-1.5")} />} />
      <Row label={t("For industries")} value={<input aria-label={t("For industries")} placeholder={t("Industries")} value={touched ? ind : industries.join(", ")} onChange={(e) => { setTouched(true); setInd(e.target.value); }} className={cx(input, "w-56 py-1.5")} />} />
      <Row label={t("Start from")} value={<select aria-label={t("Start from")} value={from} onChange={(e) => setFrom(e.target.value)} className={cx(input, "w-56 py-1.5")}><option value={BASE_EDITION}>{t("Base")}</option>{doc.editions.map((e) => <option key={e.id} value={e.id}>{e.name}</option>)}</select>} />
    </Group>
  );
}

function BlockField({ block, base, f, own, edition, cases, stats, onChange }: { block: EbookBlock; base: EbookBlock; f: (typeof BLOCK_FIELDS)[number]; own: boolean; edition: boolean; cases: ProofItem[]; stats: ProofItem[]; onChange: (v: unknown) => void }) {
  const label = own ? t("{field} · this edition's own", { field: tx(FIELD_LABEL[f]) }) : tx(FIELD_LABEL[f]);
  // On an edition, an empty field shows Base's words as its placeholder (it follows Base).
  const ph = edition ? String((Array.isArray(base[f]) ? (base[f] as string[]).join("\n") : base[f]) ?? "") : undefined;
  if (f === "proofId") {
    const p = cases.find((x) => x.id === block.proofId);
    return <Field label={tx(label)}>
      <select aria-label={tx(FIELD_LABEL[f])} value={block.proofId ?? ""} onChange={(e) => onChange(e.target.value || undefined)} className={input}><option value="">{t("None")}</option>{cases.map((c) => <option key={c.id} value={c.id}>{c.customer} · {c.title}</option>)}</select>
      {p ? <span className="text-body-2-regular text-text-tertiary">{p.tags.industries.join(", ") || t("Any industry")} · {p.stats.slice(0, 3).map((s) => `${s.value} ${s.label}`).join(" · ")}</span>
        : block.proofId ? <span className="text-body-2-regular text-text-secondary">{t("That story isn't approved: readers won't see it")}</span> : !cases.length ? <span className="text-body-2-regular text-text-tertiary">{t("Approve a case study in Proof to pick it here")}</span> : null}
    </Field>;
  }
  if (f === "proofIds") {
    const on = new Set(block.proofIds ?? []);
    return <div className="flex flex-col gap-1.5 px-1"><span className="text-body-2-medium text-text-secondary">{tx(label)}</span><div className="flex flex-wrap gap-1">
      {stats.map((s) => <button key={s.id} type="button" aria-pressed={on.has(s.id)} title={s.title} onClick={() => onChange(on.has(s.id) ? [...on].filter((x) => x !== s.id) : [...on, s.id])} className={pill(on.has(s.id))}>{s.stats[0]!.value} · {s.customer}</button>)}
      {!stats.length && <span className="text-body-2-regular text-text-tertiary">{t("Approve a stat in Proof to pick it here")}</span>}
    </div></div>;
  }
  if (f === "items") return <Field label={tx(label)}><Lines value={block.items ?? []} placeholder={ph} onChange={onChange} /></Field>;
  const v = String(block[f] ?? "");
  return <Field label={tx(label)}>{f === "text"
    ? <AutoTextarea aria-label={tx(FIELD_LABEL[f])} value={v} placeholder={ph} onChange={(e) => onChange(e.target.value)} className={cx(input, "min-h-20 resize-none")} />
    : <input aria-label={tx(FIELD_LABEL[f])} value={v} placeholder={ph} onChange={(e) => onChange(e.target.value)} className={input} />}</Field>;
}
/** One item per line; keeps what's typed (blank lines while typing) and sends the non-empty lines. */
function Lines({ value, placeholder, onChange }: { value: string[]; placeholder?: string; onChange: (v: string[]) => void }) {
  const [translationValue, setT] = useState(value.join("\n"));
  const parse = (s: string) => s.split("\n").map((x) => x.trim()).filter(Boolean);
  useEffect(() => { if (JSON.stringify(parse(translationValue)) !== JSON.stringify(value)) setT(value.join("\n")); }, [value]); // eslint-disable-line react-hooks/exhaustive-deps
  return <AutoTextarea aria-label={t("List")} value={translationValue} placeholder={placeholder} onChange={(e) => { setT(e.target.value); onChange(parse(e.target.value)); }} className={cx(input, "min-h-20 resize-none")} />;
}

