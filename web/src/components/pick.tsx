"use client";
// Searchable dropdowns. MultiPick: chips plus a search box that opens a list; type to filter, Enter or
// click to add, × to remove, Backspace removes the last. Options can come from a fixed list and/or a live search (e.g.
// LinkedIn's typeahead). `allowCustom` lets a value that isn't in the list be added (shown as "Add “…”").
import { useEffect, useMemo, useRef, useState } from "react";

type Props = { value: string[]; onChange: (v: string[]) => void; options: string[]; placeholder?: string; allowCustom?: boolean; search?: (q: string) => Promise<string[]>; max?: number; label: string };
export function MultiPick({ value, onChange, options, placeholder = "Search…", allowCustom, search, max = 50, label }: Props) {
  const [q, setQ] = useState(""); const [open, setOpen] = useState(false); const [hi, setHi] = useState(0); const [live, setLive] = useState<string[]>([]);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => { const f = (e: MouseEvent) => { if (box.current && !box.current.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, []);
  useEffect(() => { if (!search || q.trim().length < 2) { setLive([]); return; } const t = setTimeout(() => { search(q.trim()).then(setLive).catch(() => setLive([])); }, 250); return () => clearTimeout(t); }, [q, search]);
  const list = useMemo(() => {
    const n = q.trim().toLowerCase();
    const all = [...new Set([...live, ...options])].filter((o) => !value.includes(o));
    const hits = n ? all.filter((o) => o.toLowerCase().includes(n)).sort((a, b) => Number(!a.toLowerCase().startsWith(n)) - Number(!b.toLowerCase().startsWith(n))) : all;
    return hits.slice(0, 60);
  }, [q, live, options, value]);
  const custom = allowCustom && q.trim() && !list.some((o) => o.toLowerCase() === q.trim().toLowerCase()) && !value.includes(q.trim()) ? q.trim() : "";
  const add = (v: string) => { if (!v || value.includes(v) || value.length >= max) return; onChange([...value, v]); setQ(""); setHi(0); };
  const rows = [...(custom ? [`__custom__${custom}`] : []), ...list];
  return (
    <div ref={box} style={{ position: "relative" }}>
      <div className="input" style={{ display: "flex", flexWrap: "wrap", gap: 6, alignItems: "center", minHeight: 38, height: "auto", padding: "4px 8px", cursor: "text" }} onClick={() => setOpen(true)}>
        {value.map((v) => <span key={v} className="tag mute" style={{ display: "inline-flex", alignItems: "center", gap: 4 }}>{v}<button type="button" aria-label={`Remove ${v}`} onClick={(e) => { e.stopPropagation(); onChange(value.filter((x) => x !== v)); }} style={{ border: 0, background: "none", cursor: "pointer", padding: 0, color: "inherit" }}>×</button></span>)}
        <input aria-label={label} value={q} placeholder={value.length ? "Add more…" : placeholder} onFocus={() => setOpen(true)} onChange={(e) => { setQ(e.target.value); setOpen(true); setHi(0); }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") { e.preventDefault(); setHi((h) => Math.min(rows.length - 1, h + 1)); }
            else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(0, h - 1)); }
            else if (e.key === "Enter") { e.preventDefault(); const r = rows[hi]; if (r) add(r.startsWith("__custom__") ? r.slice(10) : r); }
            else if (e.key === "Backspace" && !q && value.length) onChange(value.slice(0, -1));
            else if (e.key === "Escape") setOpen(false);
          }}
          style={{ border: 0, outline: 0, flex: "1 1 120px", minWidth: 80, font: "inherit", background: "transparent", padding: "4px 2px" }} />
      </div>
      {open && rows.length > 0 && (
        <div role="listbox" style={{ position: "absolute", zIndex: 20, left: 0, right: 0, top: "calc(100% + 4px)", maxHeight: 260, overflowY: "auto", background: "var(--n0)", borderRadius: 10, boxShadow: "var(--pop, 0 8px 24px rgba(0,0,0,.14))", padding: 4 }}>
          {rows.map((r, i) => { const c = r.startsWith("__custom__"); const v = c ? r.slice(10) : r; return (
            <button key={r} type="button" role="option" aria-selected={i === hi} onMouseEnter={() => setHi(i)} onClick={() => add(v)}
              style={{ display: "block", width: "100%", textAlign: "left", border: 0, borderRadius: 6, padding: "7px 10px", font: "inherit", fontSize: "var(--t-md)", cursor: "pointer", background: i === hi ? "var(--n50)" : "transparent", color: "var(--ink)" }}>
              {c ? <>Add “{v}”</> : v}{live.includes(v) && !options.includes(v) && <span className="tiny dim"> · LinkedIn</span>}</button>); })}
        </div>)}
    </div>
  );
}

/** One value from a long list, searchable (a select would be too long to scroll). */
export function Pick({ value, onChange, options, label, placeholder = "Search…" }: { value: string; onChange: (v: string) => void; options: string[]; label: string; placeholder?: string }) {
  return <MultiPick label={label} value={value ? [value] : []} onChange={(v) => onChange(v[v.length - 1] ?? "")} options={options} placeholder={placeholder} max={2} />;
}
