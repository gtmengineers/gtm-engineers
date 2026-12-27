"use client";
// Pick several from a list: chips for what's picked, a search box that opens the list, arrow keys + Enter, Backspace
// removes the last chip. `free` lets people add their own words too (job titles, tools); without it only list items
// can be picked (countries, industries).
import { useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";

export function MultiPick({ value, options, onChange, placeholder, free, label }: { value: string[]; options: string[]; onChange: (v: string[]) => void; placeholder: string; free?: boolean; label: string }) {
  const [q, setQ] = useState(""); const [open, setOpen] = useState(false); const [hi, setHi] = useState(0);
  const box = useRef<HTMLDivElement>(null); const inp = useRef<HTMLInputElement>(null);
  const picked = new Set(value.map((x) => x.toLowerCase()));
  const list = useMemo(() => {
    const t = q.trim().toLowerCase();
    const m = options.filter((o) => !picked.has(o.toLowerCase()) && (!t || o.toLowerCase().includes(t)));
    // Starts-with first, then contains.
    return m.sort((a, b) => Number(!a.toLowerCase().startsWith(t)) - Number(!b.toLowerCase().startsWith(t))).slice(0, 60);
  }, [q, options, value]); // eslint-disable-line react-hooks/exhaustive-deps
  const canFree = free && q.trim() && !picked.has(q.trim().toLowerCase()) && !options.some((o) => o.toLowerCase() === q.trim().toLowerCase());
  const rows = canFree ? [...list, `__free__${q.trim()}`] : list;
  useEffect(() => { setHi(0); }, [q]);
  useEffect(() => {
    if (!open) return;
    const off = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", off); return () => document.removeEventListener("mousedown", off);
  }, [open]);
  const add = (x: string) => { onChange([...value, x]); setQ(""); inp.current?.focus(); };
  const pick = (r: string) => add(r.startsWith("__free__") ? r.slice(8) : r);
  return (
    <div className={`mp ${open ? "open" : ""}`} ref={box} onClick={() => inp.current?.focus()}>
      {value.map((x) => <span key={x} className="mpchip">{x}<button type="button" aria-label={`Remove ${x}`} onClick={(e) => { e.stopPropagation(); onChange(value.filter((y) => y !== x)); }}><Icon name="x" size={11} /></button></span>)}
      <input ref={inp} className="mpin" aria-label={label} placeholder={value.length ? "" : placeholder} value={q}
        onFocus={() => setOpen(true)} onChange={(e) => { setQ(e.target.value); setOpen(true); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") { e.preventDefault(); setOpen(true); setHi((h) => Math.min(h + 1, rows.length - 1)); }
          else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(h - 1, 0)); }
          else if (e.key === "Enter") { e.preventDefault(); if (rows[hi]) pick(rows[hi]!); }
          else if (e.key === "Escape") setOpen(false);
          else if (e.key === "Backspace" && !q && value.length) onChange(value.slice(0, -1));
        }} />
      {open && rows.length > 0 && <div className="mplist" role="listbox" aria-label={label}>
        {rows.map((r, i) => <button type="button" role="option" aria-selected={i === hi} key={r} className={i === hi ? "hi" : ""} onMouseEnter={() => setHi(i)} onMouseDown={(e) => { e.preventDefault(); pick(r); }}>
          {r.startsWith("__free__") ? <><Icon name="plus" size={12} />Add “{r.slice(8)}”</> : r}
        </button>)}
      </div>}
      {open && !rows.length && <div className="mplist"><span className="mpnone">{free ? "Type to add your own" : "No match"}</span></div>}
    </div>
  );
}

/** Tick several fixed choices (company size, never contact). */
export function ChipToggles({ value, options, onChange, label }: { value: string[]; options: string[]; onChange: (v: string[]) => void; label: string }) {
  return <div className="chips" role="group" aria-label={label}>{options.map((o) => { const on = value.includes(o); return <button key={o} type="button" aria-pressed={on} className={on ? "on" : ""} onClick={() => onChange(on ? value.filter((x) => x !== o) : [...value, o])}>{o}</button>; })}</div>;
}

export type PickOption = { value: string; label?: string; hint?: string };

/** Pick one from a long list: type to search, arrow keys + Enter, Escape closes. `free` turns what they typed into a value
 *  when it's valid ("owner/name", a folder path), or null; the list then offers "Use …". Shows at most 100 matches;
 *  typing narrows the rest. */
export function OnePick({ value, options, onChange, placeholder, label, free, loading, disabled, empty }: {
  value: string; options: PickOption[]; onChange: (v: string) => void; placeholder: string; label: string;
  free?: (typed: string) => string | null; loading?: boolean; disabled?: boolean; empty?: string;
}) {
  const [q, setQ] = useState(""); const [open, setOpen] = useState(false); const [hi, setHi] = useState(0);
  const box = useRef<HTMLDivElement>(null); const inp = useRef<HTMLInputElement>(null);
  const cur = options.find((o) => o.value === value);
  const shown = cur?.label ?? value;
  const list = useMemo(() => {
    const t = q.trim().toLowerCase();
    const m = options.filter((o) => !t || (o.label ?? o.value).toLowerCase().includes(t));
    return (t ? m.sort((a, b) => Number(!(a.label ?? a.value).toLowerCase().startsWith(t)) - Number(!(b.label ?? b.value).toLowerCase().startsWith(t))) : m).slice(0, 100);
  }, [q, options]);
  const typed = free && q.trim() ? free(q.trim()) : null;
  const freeRow = typed && !options.some((o) => o.value.toLowerCase() === typed.toLowerCase()) ? typed : null;
  const rows: (PickOption & { free?: boolean })[] = freeRow ? [...list, { value: freeRow, free: true }] : list;
  useEffect(() => { setHi(0); }, [q]);
  useEffect(() => {
    if (!open) return;
    const off = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) { setOpen(false); setQ(""); } };
    document.addEventListener("mousedown", off); return () => document.removeEventListener("mousedown", off);
  }, [open]);
  const pick = (v: string) => { setOpen(false); setQ(""); inp.current?.blur(); if (v !== value) onChange(v); };
  const more = options.length > list.length && !q.trim() ? options.length - list.length : 0;
  return (
    <div className={`mp onepick ${open ? "open" : ""} ${disabled ? "off" : ""}`} ref={box} onClick={() => !disabled && inp.current?.focus()}>
      <input ref={inp} className="mpin" aria-label={label} role="combobox" aria-expanded={open} disabled={disabled}
        placeholder={open ? shown || placeholder : placeholder} value={open ? q : shown}
        onFocus={() => { setOpen(true); setQ(""); }} onChange={(e) => { setQ(e.target.value); setOpen(true); }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") { e.preventDefault(); setOpen(true); setHi((h) => Math.min(h + 1, rows.length - 1)); }
          else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(h - 1, 0)); }
          else if (e.key === "Enter") { e.preventDefault(); if (rows[hi]) pick(rows[hi]!.value); }
          else if (e.key === "Escape") { setOpen(false); setQ(""); inp.current?.blur(); }
        }} />
      {loading ? <span className="spin" aria-label="Loading" /> : <Icon name="updown" size={12} />}
      {open && <div className="mplist" role="listbox" aria-label={label}>
        {rows.map((r, i) => <button type="button" role="option" aria-selected={r.value === value} key={(r.free ? "free:" : "") + r.value} className={`${i === hi ? "hi" : ""} ${r.value === value && !r.free ? "on" : ""}`} onMouseEnter={() => setHi(i)} onMouseDown={(e) => { e.preventDefault(); pick(r.value); }}>
          {r.free ? <><Icon name="plus" size={12} />Use “{r.value}”</> : <><span className="mplabel">{r.label ?? r.value}</span>{r.hint && <span className="mphint">{r.hint}</span>}</>}
        </button>)}
        {!rows.length && <span className="mpnone">{loading ? "Loading…" : q.trim() ? (free ? "No match · type the full name" : "No match") : empty ?? "Nothing to pick yet"}</span>}
        {more > 0 && <span className="mpnone">{more.toLocaleString("en-US")} more · type to search</span>}
      </div>}
    </div>
  );
}
