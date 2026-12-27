"use client";
// Brand fonts: a heading and a body font, each picked from the whole Google Fonts catalog (data/google-fonts.json, a
// copy of fonts.google.com/metadata/fonts; never fetched at runtime). Each name in the list is drawn in its own font: the
// stylesheet is fetched from Google only for rows on screen, and only for the letters of the name (`text=`), so scrolling
// the list stays light. The picked fonts load in full for the preview.
import { useEffect, useMemo, useRef, useState } from "react";

type Cat = "sans" | "serif" | "display" | "handwriting" | "mono";
type GFont = { f: string; c: Cat; w?: number; x?: 1 };
const CATS: [Cat | "all", string][] = [["all", "All"], ["sans", "Sans"], ["serif", "Serif"], ["display", "Display"], ["handwriting", "Handwriting"], ["mono", "Mono"]];
const CAT_LABEL: Record<Cat, string> = { sans: "Sans serif", serif: "Serif", display: "Display", handwriting: "Handwriting", mono: "Monospace" };
const PAGE = 60;

let catalogue: Promise<GFont[]> | null = null;
const loadCatalogue = () => (catalogue ??= import("@/data/google-fonts.json").then((m) => (m.default as { fonts: GFont[] }).fonts));

const loaded = new Set<string>();
const fam = (f: string) => encodeURIComponent(f).replace(/%20/g, "+");
function addSheet(href: string) {
  if (typeof document === "undefined" || loaded.has(href)) return;
  loaded.add(href);
  const l = document.createElement("link"); l.rel = "stylesheet"; l.href = href; document.head.appendChild(l);
}
/** Just the letters of the name, for a row in the list. */
function loadName(g: GFont) {
  addSheet(`https://fonts.googleapis.com/css2?family=${fam(g.f)}${g.w ? `:wght@${g.w}` : ""}&text=${encodeURIComponent(g.f + "Aa")}&display=swap`);
}
/** The whole font, regular and bold (bold separately: a font without it would fail the whole request). */
export function loadFull(family: string, w?: number) {
  if (!family) return;
  addSheet(`https://fonts.googleapis.com/css2?family=${fam(family)}${w ? `:wght@${w}` : ""}&display=swap`);
  addSheet(`https://fonts.googleapis.com/css2?family=${fam(family)}:wght@700&display=swap`);
}
const stack = (f: string, c?: Cat) => `"${f}", ${c === "serif" ? "serif" : c === "mono" ? "monospace" : c === "handwriting" ? "cursive" : "sans-serif"}`;

/** `site` = the font read from the company's site (a Google Font); `from` = the site's own font when it isn't on Google Fonts
 *  and `site` is its closest match. */
export function FontPicker({ label, value, site, from, onPick }: { label: string; value: string; site?: string; from?: string; onPick: (f: string) => void }) {
  const [open, setOpen] = useState(false);
  const [all, setAll] = useState<GFont[] | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const cur = all?.find((g) => g.f === value);
  useEffect(() => { loadCatalogue().then(setAll); }, []);
  useEffect(() => { if (all) loadFull(value, cur?.w); }, [all, value, cur?.w]);
  useEffect(() => {
    if (!open) return;
    const off = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", off); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", off); document.removeEventListener("keydown", esc); };
  }, [open]);
  return (
    <div className="bfpick" ref={box}>
      <span className="bflabel">{label}</span>
      <button type="button" className="bfbtn" aria-haspopup="listbox" aria-expanded={open} onClick={() => setOpen((o) => !o)} title={`Change the ${label.toLowerCase()} font`}>
        <span className="bfname" style={{ fontFamily: stack(value, cur?.c) }}>{value || "Pick a font"}</span>
        <svg className="bfchev" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden><path d="m6 9 6 6 6-6" /></svg>
      </button>
      {site && site === value && <span className="bfsite" title={from ? `Your site uses ${from}. Only Google Fonts work in your pages, so this is the closest one.` : "Read from your website"}>{from ? `Closest match to ${from}` : "From your site"}</span>}
      {site && site !== value && <button type="button" className="bfsite bfuse" onClick={() => onPick(site)} title={from ? `Closest match to ${from}, your site's font` : "The font your website uses"}>Use font from your site: {site}</button>}
      {open && <FontMenu all={all} value={value} site={site} from={from} onPick={(f) => { onPick(f); setOpen(false); }} />}
    </div>
  );
}

function FontMenu({ all, value, site, from, onPick }: { all: GFont[] | null; value: string; site?: string; from?: string; onPick: (f: string) => void }) {
  const [q, setQ] = useState("");
  const [cat, setCat] = useState<Cat | "all">("all");
  const [n, setN] = useState(PAGE);
  const [hi, setHi] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const hits = useMemo(() => {
    if (!all) return [];
    const s = q.trim().toLowerCase();
    const f = all.filter((g) => (cat === "all" || g.c === cat) && (!s || g.f.toLowerCase().includes(s)));
    // Names that start with the search come first.
    return s ? [...f.filter((g) => g.f.toLowerCase().startsWith(s)), ...f.filter((g) => !g.f.toLowerCase().startsWith(s))] : f;
  }, [all, q, cat]);
  useEffect(() => { setN(PAGE); setHi(0); list.current?.scrollTo({ top: 0 }); }, [q, cat]);
  const shown = useMemo(() => hits.slice(0, n), [hits, n]);

  // Load a row's letters once it scrolls into view.
  useEffect(() => {
    const root = list.current; if (!root) return;
    const io = new IntersectionObserver((es) => {
      for (const e of es) if (e.isIntersecting) { const g = shown[Number((e.target as HTMLElement).dataset.i)]; if (g) loadName(g); io.unobserve(e.target); }
    }, { root, rootMargin: "120px 0px" });
    root.querySelectorAll<HTMLElement>("[data-i]").forEach((el) => io.observe(el));
    return () => io.disconnect();
  }, [shown]);

  const onScroll = (e: React.UIEvent<HTMLDivElement>) => { const t = e.currentTarget; if (t.scrollTop + t.clientHeight > t.scrollHeight - 200 && n < hits.length) setN((x) => x + PAGE); };
  const key = (e: React.KeyboardEvent) => {
    if (e.key === "ArrowDown") { e.preventDefault(); setHi((h) => Math.min(h + 1, shown.length - 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); setHi((h) => Math.max(h - 1, 0)); }
    else if (e.key === "Enter" && shown[hi]) { e.preventDefault(); onPick(shown[hi]!.f); }
  };
  useEffect(() => { list.current?.querySelector<HTMLElement>(`[data-i="${hi}"]`)?.scrollIntoView({ block: "nearest" }); }, [hi]);

  return (
    <div className="bfmenu" role="dialog" aria-label="Pick a font">
      <input className="input" autoFocus placeholder={all ? `Search ${all.length.toLocaleString("en-US")} Google fonts` : "Loading fonts…"} aria-label="Search fonts" value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={key} />
      <div className="chips bfcats" role="tablist">{CATS.map(([k, l]) => <button key={k} type="button" role="tab" aria-selected={cat === k} className={cat === k ? "on" : ""} onClick={() => setCat(k)}>{l}</button>)}</div>
      <div className="bflist" ref={list} onScroll={onScroll} role="listbox" aria-label="Fonts">
        {all && !hits.length && <div className="bfnone small dim">No font called “{q}”</div>}
        {shown.map((g, i) => (
          <button key={g.f} type="button" role="option" aria-selected={g.f === value} data-i={i} className={`bfrow ${i === hi ? "hi" : ""} ${g.f === value ? "on" : ""}`} onMouseEnter={() => setHi(i)} onClick={() => onPick(g.f)} title={g.x ? `${g.f} · made for another alphabet` : g.f}>
            <span className="bfrname" style={{ fontFamily: stack(g.f, g.c) }}>{g.f}</span>
            {g.f === site && <span className="tag mute" title={from ? `Closest match to ${from}` : undefined}>{from ? "Closest match" : "From your site"}</span>}
            <span className="tiny dim">{CAT_LABEL[g.c]}</span>
            {g.f === value && <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden><path d="M20 6 9 17l-5-5" /></svg>}
          </button>
        ))}
      </div>
    </div>
  );
}

/** A heading and a line of body text in the picked fonts and colors. */
export function FontSample({ head, body, ink, accent }: { head: string; body: string; ink?: string; accent?: string }) {
  // A color too pale to read on white falls back to the default ink.
  const light = (h?: string) => { const m = h && /^#([0-9a-f]{6})$/i.exec(h); if (!m) return true; const n = parseInt(m[1]!, 16); return (0.299 * (n >> 16) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255 > 0.72; };
  if (light(ink)) ink = undefined; if (light(accent)) accent = undefined;
  return (
    <div className="bfsample" title="How your fonts look together">
      <div className="bfsh" style={{ fontFamily: stack(head), color: ink }}>Grow pipeline without growing headcount</div>
      <div className="bfsb" style={{ fontFamily: stack(body) }}>Your team gets research, briefs and checks every week, so more of the work ships on time. <span style={{ color: accent, fontWeight: 600 }}>See how it works</span></div>
    </div>
  );
}
