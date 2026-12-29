"use client";
// "Your pictures" in the page editor: Upload picture on every picture field, the company's shelf of
// pictures (uploads + approved creatives), and drop a file on a picture on the page. One list per tab, shared by every
// picker (module store), so an upload shows everywhere at once.
import { fitPicture } from "@/lib/fit-picture";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Icon } from "@/components/icons";

export type Picture = { id: string; path: string; name: string; source: "upload" | "creative" };
type Creative = { id: string; name: string; view: string | null };
type State = { pictures: Picture[]; creatives: Creative[]; loaded: boolean; error: string };

let state: State = { pictures: [], creatives: [], loaded: false, error: "" };
const subs = new Set<() => void>();
const set = (p: Partial<State>) => { state = { ...state, ...p }; subs.forEach((f) => f()); };
let loading: Promise<void> | null = null;
export function loadPictures(force = false) {
  if (loading && !force) return loading;
  loading = fetch("/api/abm/lp/pictures").then(async (r) => {
    const j = await r.json().catch(() => null);
    if (!r.ok) { set({ loaded: true, error: j?.error ?? "Couldn't load your pictures" }); return; }
    set({ pictures: j.pictures ?? [], creatives: j.creatives ?? [], loaded: true, error: "" });
  }).catch(() => set({ loaded: true, error: "Couldn't load your pictures" }));
  return loading;
}
export function usePictures() {
  const s = useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, () => state, () => state);
  useEffect(() => { if (!state.loaded) void loadPictures(); }, []);
  return s;
}
/** Uploads one file → the new picture (or throws with a plain message). */
export async function uploadPicture(picked: File): Promise<Picture> {
  const f = await fitPicture(picked);
  if (!/^image\/(png|jpeg|webp)$/.test(f.type)) throw new Error("Use a picture");
  const fd = new FormData(); fd.append("file", f);
  const r = await fetch("/api/abm/lp/pictures", { method: "POST", body: fd }); const j = await r.json().catch(() => null);
  if (!r.ok || !j?.picture) throw new Error(j?.error ?? "Couldn't upload that picture");
  set({ pictures: [j.picture, ...state.pictures] });
  return j.picture;
}
async function copyCreative(id: string): Promise<Picture> {
  const r = await fetch("/api/abm/lp/pictures", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ creative: id }) });
  const j = await r.json().catch(() => null);
  if (!r.ok || !j?.picture) throw new Error(j?.error ?? "Couldn't use that creative");
  set({ pictures: [j.picture, ...state.pictures.filter((p) => p.id !== j.picture.id)], creatives: state.creatives.filter((c) => c.id !== id) });
  return j.picture;
}
async function removePicture(id: string) {
  const r = await fetch(`/api/abm/lp/pictures?id=${id}`, { method: "DELETE" }); const j = await r.json().catch(() => null);
  if (!r.ok) throw new Error(j?.error ?? "Couldn't remove it");
  set({ pictures: state.pictures.filter((p) => p.id !== id) });
}

/** Upload button + the shelf. `onPick` gets the picture's path (what the field stores). */
export function PictureShelf({ value, onPick, compact }: { value?: string; onPick: (path: string) => void; compact?: boolean }) {
  const s = usePictures();
  const [open, setOpen] = useState(false); const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const file = useRef<HTMLInputElement>(null);
  const run = async (what: string, f: () => Promise<void>) => { setBusy(what); setErr(""); try { await f(); } catch (e) { setErr((e as Error).message); } finally { setBusy(""); } };
  const count = s.pictures.length + s.creatives.length;
  return (
    <div className="lpe-shelf" data-pictures>
      <div className="row" style={{ gap: 6, flexWrap: "wrap" }}>
        <input ref={file} type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) void run("up", async () => onPick((await uploadPicture(f)).path)); }} />
        <button type="button" className="btn small" disabled={!!busy} onClick={() => file.current?.click()}><Icon name="image" size={13} />{busy === "up" ? "Uploading…" : "Upload picture"}</button>
        <button type="button" className={`btn ghost small${open ? " on" : ""}`} aria-expanded={open} onClick={() => setOpen((o) => !o)} title="Pictures you've uploaded, and approved creatives">
          Your pictures{count ? ` · ${count}` : ""}</button>
      </div>
      {err && <small className="lpe-pics-err" role="alert">{err}</small>}
      {open && (
        <div className={`lpe-pics-grid${compact ? " sm" : ""}`}>
          {!s.loaded && <small className="dim">Loading…</small>}
          {s.loaded && !count && <small className="dim">Nothing yet. Upload a picture, or drop one on the page.</small>}
          {s.pictures.map((p) => (
            <div key={p.id} className={`lpe-pic${value === p.path ? " on" : ""}`}>
              <button type="button" className="pic" title={`Use ${p.name || "this picture"}`} onClick={() => onPick(p.path)}><img src={p.path} alt={p.name} loading="lazy" /></button>
              <button type="button" className="x" aria-label={`Remove ${p.name || "picture"}`} title="Remove from your pictures" disabled={!!busy} onClick={() => void run(`rm${p.id}`, () => removePicture(p.id))}><Icon name="x" size={11} /></button>
            </div>))}
          {s.creatives.map((c) => (
            <div key={c.id} className="lpe-pic">
              <button type="button" className="pic" title={`Use the approved creative ${c.name}`} disabled={!!busy} onClick={() => void run(`cr${c.id}`, async () => onPick((await copyCreative(c.id)).path))}>
                {c.view ? <img src={c.view} alt={c.name} loading="lazy" /> : <span>{c.name}</span>}<i className="tag">Creative</i></button>
            </div>))}
        </div>)}
    </div>);
}

/** Which part of a list field's line holds a picture ("Speakers (Name | Role | photo link)" → 2); -1 when none.
 *  A one-part list of names or logo links (the logo bar) → 0: a picked picture adds a line. */
export function picturePart(label: string): number {
  const inner = /\(([^)]*)\)/.exec(label)?.[1] ?? label;
  const parts = inner.split("|").map((x) => x.trim());
  return parts.findIndex((x) => /(picture|photo|logo) links?$/i.test(x));
}
/** Puts a picture into one line of a list field: the logo bar adds a line; other lists fill that line's picture part. */
export function setListPicture(value: string, part: number, line: number, path: string): string {
  const lines = value.split("\n").filter((l) => l.trim());
  if (part === 0) return [...lines, path].join("\n");
  const cur = (lines[line] ?? "").split("|").map((x) => x.trim());
  while (cur.length <= part) cur.push("");
  cur[part] = path;
  lines[line] = cur.join(" | ");
  return lines.join("\n");
}

/** A list field's picture picker: pick the line, then a picture. */
export function ListPictures({ value, label, onChange }: { value: string; label: string; onChange: (v: string) => void }) {
  const part = picturePart(label);
  const lines = value.split("\n").filter((l) => l.trim());
  const [line, setLine] = useState(0);
  if (part < 0) return null;
  return (
    <div className="lpe-listpic">
      {part > 0 && lines.length > 1 && (
        <select className="input" value={line} onChange={(e) => setLine(Number(e.target.value))} aria-label="Which line gets the picture">
          {lines.map((l, i) => <option key={i} value={i}>{l.split("|")[0]!.trim().slice(0, 40) || `Line ${i + 1}`}</option>)}
        </select>)}
      <PictureShelf compact onPick={(p) => onChange(setListPicture(value, part, part > 0 ? Math.min(line, Math.max(0, lines.length - 1)) : 0, p))} />
    </div>);
}
