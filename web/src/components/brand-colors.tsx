"use client";
// Brand colors: the ones read from the site, in order (first = main, second = accent). Add one with the picker or a hex
// code, edit, remove, drag or move to reorder, make one the main color, or paste a list from a brand guide.
import { useState } from "react";

const MAX = 12;
const ROLE = ["Main", "Accent", "Background", "Extra"];
const roleOf = (i: number) => ROLE[i] ?? "Extra";

/** "#abc", "abc", "#aabbcc" or "aabbcc" → "#aabbcc"; anything else → null. */
export function normHex(s: string): string | null {
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(s.trim());
  if (!m) return null;
  const h = m[1]!.length === 3 ? m[1]!.split("").map((c) => c + c).join("") : m[1]!;
  return `#${h.toUpperCase()}`;
}
/** Every hex code or rgb() in pasted text, in order, without repeats. */
export function parseColours(text: string): string[] {
  const out: string[] = [];
  const re = /#([0-9a-f]{6}|[0-9a-f]{3})\b|\brgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})|\b([0-9a-f]{6})\b/gi;
  for (const m of text.matchAll(re)) {
    let h: string | null = null;
    if (m[1]) h = normHex(m[1]);
    else if (m[2]) h = `#${[m[2], m[3], m[4]].map((v) => Math.min(255, Number(v)).toString(16).padStart(2, "0")).join("").toUpperCase()}`;
    else if (m[5] && /[a-f]/i.test(m[5]) && /\d/.test(m[5])) h = normHex(m[5]);   // a bare 6-letter word only if it mixes digits and letters
    if (h && !out.includes(h)) out.push(h);
  }
  return out;
}

export function BrandColours({ colors, onChange }: { colors: string[]; onChange: (c: string[]) => void }) {
  const [adding, setAdding] = useState(false);
  const [pasting, setPasting] = useState(false);
  const [drag, setDrag] = useState<number | null>(null);
  const move = (from: number, to: number) => { if (to < 0 || to >= colors.length || from === to) return; const c = [...colors]; const [x] = c.splice(from, 1); c.splice(to, 0, x!); onChange(c); };
  const set = (i: number, v: string) => onChange(colors.map((x, j) => (j === i ? v : x)));
  const full = colors.length >= MAX;
  return (
    <div className="bccol">
      <div className="bcgrid">
        {colors.length === 0 && <span className="small dim">None found on your site</span>}
        {colors.map((c, i) => (
          <div key={i} className={`bcsw ${drag === i ? "drag" : ""}`} draggable onDragStart={() => setDrag(i)} onDragEnd={() => setDrag(null)} onDragOver={(e) => e.preventDefault()} onDrop={() => { if (drag !== null) move(drag, i); setDrag(null); }}>
            <label className="bcchip" style={{ background: c }} title="Change color"><input type="color" value={c.length === 7 ? c.toLowerCase() : "#000000"} onChange={(e) => set(i, e.target.value.toUpperCase())} aria-label={`${roleOf(i)} color`} /></label>
            <div className="bcmeta">
              <span className="bcrole">{roleOf(i)}</span>
              <HexInput value={c} onSave={(v) => set(i, v)} />
            </div>
            <div className="bcacts">
              {i > 0 && <button type="button" className="bcact" title="Make main color" aria-label="Make main color" onClick={() => move(i, 0)}><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M12 2l3.09 6.26L22 9.27l-5 4.87 1.18 6.88L12 17.77l-6.18 3.25L7 14.14 2 9.27l6.91-1.01L12 2z" /></svg></button>}
              {i > 0 && <button type="button" className="bcact" title="Move left" aria-label="Move left" onClick={() => move(i, i - 1)}><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="m15 18-6-6 6-6" /></svg></button>}
              {i < colors.length - 1 && <button type="button" className="bcact" title="Move right" aria-label="Move right" onClick={() => move(i, i + 1)}><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="m9 18 6-6-6-6" /></svg></button>}
              <button type="button" className="bcact" title="Remove color" aria-label="Remove color" onClick={() => onChange(colors.filter((_, j) => j !== i))}><svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M18 6 6 18M6 6l12 12" /></svg></button>
            </div>
          </div>
        ))}
      </div>
      {adding && <AddColour onAdd={(h) => { if (!colors.includes(h)) onChange([...colors, h]); setAdding(false); }} onCancel={() => setAdding(false)} />}
      {pasting && <PasteColours have={colors} room={MAX - colors.length} onAdd={(list) => { onChange([...colors, ...list].slice(0, MAX)); setPasting(false); }} onCancel={() => setPasting(false)} />}
      {!adding && !pasting && <div className="row" style={{ gap: 8 }}>
        <button type="button" className="btn small" disabled={full} title={full ? `Up to ${MAX} colors` : undefined} onClick={() => setAdding(true)}>Add color</button>
        <button type="button" className="btn ghost small" disabled={full} title="Paste hex codes from your brand guide" onClick={() => setPasting(true)}>Paste colors</button>
      </div>}
    </div>
  );
}

function HexInput({ value, onSave }: { value: string; onSave: (v: string) => void }) {
  const [v, setV] = useState(value); const [was, setWas] = useState(value);
  if (was !== value) { setWas(value); setV(value); }
  const ok = normHex(v);
  const save = () => { if (ok && ok !== value) onSave(ok); else setV(value); };
  return <input className={`bchex mono ${ok ? "" : "bad"}`} aria-label="Hex code" value={v} spellCheck={false} maxLength={7} onChange={(e) => setV(e.target.value)} onBlur={save} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") { setV(value); (e.target as HTMLInputElement).blur(); } }} />;
}

function AddColour({ onAdd, onCancel }: { onAdd: (h: string) => void; onCancel: () => void }) {
  const [v, setV] = useState("#3D4EE6");
  const ok = normHex(v);
  return (
    <div className="bcadd">
      <label className="bcchip" style={{ background: ok ?? "transparent" }} title="Pick a color"><input type="color" value={(ok ?? "#000000").toLowerCase()} onChange={(e) => setV(e.target.value.toUpperCase())} aria-label="Pick a color" /></label>
      <input className={`input mono bcaddhex ${ok ? "" : "bad"}`} aria-label="Hex code" autoFocus value={v} maxLength={7} spellCheck={false} onChange={(e) => setV(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && ok) onAdd(ok); if (e.key === "Escape") onCancel(); }} />
      <button type="button" className="btn primary small" disabled={!ok} onClick={() => ok && onAdd(ok)}>Add color</button>
      <button type="button" className="btn ghost small" onClick={onCancel}>Cancel</button>
    </div>
  );
}

function PasteColours({ have, room, onAdd, onCancel }: { have: string[]; room: number; onAdd: (l: string[]) => void; onCancel: () => void }) {
  const [t, setT] = useState("");
  const found = parseColours(t).filter((h) => !have.includes(h));
  const take = found.slice(0, room);
  return (
    <div className="bcpaste">
      <textarea className="input mono" rows={3} autoFocus aria-label="Paste colors" placeholder="#1F3A5F, #F2B134, rgb(46, 125, 91)…" value={t} onChange={(e) => setT(e.target.value)} />
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        {take.map((h) => <span key={h} className="bcfound" title={h}><i style={{ background: h }} />{h}</span>)}
        {t.trim() && !found.length && <span className="small dim">No new color codes found</span>}
        {found.length > room && <span className="small dim" title={`Up to ${MAX} colors`}>{found.length - room} left out</span>}
        <span className="grow" />
        <button type="button" className="btn ghost small" onClick={onCancel}>Cancel</button>
        <button type="button" className="btn primary small" disabled={!take.length} onClick={() => onAdd(take)}>{take.length ? `Add ${take.length} color${take.length === 1 ? "" : "s"}` : "Add colors"}</button>
      </div>
    </div>
  );
}
