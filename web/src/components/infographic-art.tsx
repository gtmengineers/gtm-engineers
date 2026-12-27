// The infographic, drawn in code at LinkedIn's 4:5 (1080×1350). Ten styles to choose from, each with its own fonts,
// colors, shapes, highlight, background and notes. Every diagram (path, layers, iceberg, rings, table…) is drawn
// through the same few pieces (S = a region, P = a shape, Tx = text, Chips = keyword boxes), so a style changes
// everything at once.
// No image model: every word is real text, so it stays sharp and editable.
import { createContext, forwardRef, useContext, useId, type ReactNode } from "react";
import { chipsOf, type Infographic, type IgPoint, type SlideSpec } from "@/lib/infographic";

const W = 1080, H = 1350, X = 64, IW = W - X * 2;

// ---- styles -------------------------------------------------------------------------------------------------------
export type StyleId = "pastel" | "pop" | "midnight" | "editorial" | "minimal" | "sketch";
type Hue = { bg: string; mid: string; ink: string };
type HueKey = "pink" | "yellow" | "green" | "blue" | "purple" | "orange";
type HueSet = Record<HueKey, Hue>;
type Style = {
  id: StyleId; name: string; hint: string; dark: boolean;
  bg: string; ink: string; dim: string; line: string;
  font: string; head: string; hand: string; headW: number; headCase?: "upper"; headTrack?: number; wf: number; headWf?: number;
  hues: HueSet; outline?: string; stroke: number; radius: number; shadow: "none" | "hard" | "soft" | "glow"; shadowColor?: string; rough?: boolean;
  chip: string; chipLine: string; chipInk: string; chipStroke: number; chipR: number;
  hl?: string; hlInk?: string; hlMode: "pill" | "marker" | "underline" | "color" | "outline"; onInk: string; note?: string;
  decor: "none" | "dots" | "paper";
};
const SANS = "'Avenir Next', Avenir, 'Nunito Sans', 'Segoe UI', 'Helvetica Neue', Arial, sans-serif";
const HAND = "'Bradley Hand', 'Segoe Print', 'Marker Felt', 'Comic Sans MS', cursive";
const PASTEL: HueSet = {
  pink: { bg: "#FDE4E2", mid: "#F2ABA4", ink: "#C2453B" }, yellow: { bg: "#FFF2C9", mid: "#F2CF62", ink: "#9A6B00" },
  green: { bg: "#DFF2D8", mid: "#9BD18B", ink: "#2E7D32" }, blue: { bg: "#DDEBFC", mid: "#99BEF0", ink: "#2A5DB0" },
  purple: { bg: "#ECE4FC", mid: "#BFA8EE", ink: "#5E3FB8" }, orange: { bg: "#FFE6D3", mid: "#F4B483", ink: "#B0561C" },
};
const hex = (h: string) => { const n = parseInt(h.replace("#", ""), 16); return [n >> 16, (n >> 8) & 255, n & 255] as const; };
const mix = (a: string, b: string, t: number) => { const [r1, g1, b1] = hex(a), [r2, g2, b2] = hex(b); const m = (x: number, y: number) => Math.round(x + (y - x) * t); return `#${((m(r1, r2) << 16) | (m(g1, g2) << 8) | m(b1, b2)).toString(16).padStart(6, "0")}`; };
const lum = (h: string) => { const [r, g, b] = hex(h); return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255; };
const set = (f: (k: HueKey) => Hue): HueSet => ({ pink: f("pink"), yellow: f("yellow"), green: f("green"), blue: f("blue"), purple: f("purple"), orange: f("orange") });
const flat = (cols: Record<HueKey, string>, ink = "#111111"): HueSet => set((k) => ({ bg: cols[k], mid: cols[k], ink }));
const glow = (cols: Record<HueKey, string>, bg: string): HueSet => set((k) => ({ bg: mix(cols[k], bg, 0.86), mid: cols[k], ink: cols[k] }));

export const STYLES: Style[] = [
  { id: "pastel", name: "Pastel", hint: "Soft colors, handwritten notes", dark: false, bg: "#FBFAF6", ink: "#1E1F24", dim: "#6C6E77", line: "#E3DFD5", font: SANS, head: SANS, hand: HAND, headW: 700, wf: 1,
    hues: PASTEL, stroke: 2, radius: 1, shadow: "none", chip: "#FFFFFF", chipLine: "#D8D3C7", chipInk: "#2A2B30", chipStroke: 1.6, chipR: 0.38, hlMode: "pill", onInk: "#FFFFFF", decor: "none" },
  { id: "pop", name: "Bold Pop", hint: "Bright colors, thick outlines", dark: false, bg: "#FFF6E5", ink: "#111111", dim: "#3A3A3A", line: "#111111", font: SANS, head: "Futura, 'Trebuchet MS', 'Avenir Next', Arial, sans-serif", hand: "'Marker Felt', 'Comic Sans MS', cursive", headW: 800, headCase: "upper", headTrack: 0.5, wf: 1, headWf: 1.08,
    hues: flat({ pink: "#FF8FB1", yellow: "#FFD43B", green: "#7BE495", blue: "#74C0FC", purple: "#B197FC", orange: "#FFA94D" }), outline: "#111111", stroke: 4, radius: 0.55, shadow: "hard", shadowColor: "#111111",
    chip: "#FFFFFF", chipLine: "#111111", chipInk: "#111111", chipStroke: 2.5, chipR: 0.25, hl: "#FFD43B", hlInk: "#111111", hlMode: "marker", onInk: "#FFFFFF", note: "#111111", decor: "dots" },
  { id: "midnight", name: "Midnight Neon", hint: "Dark, glowing", dark: true, bg: "#0B0D17", ink: "#F5F7FF", dim: "#8A91B4", line: "#252A44", font: SANS, head: SANS, hand: HAND, headW: 700, wf: 1,
    hues: glow({ pink: "#F472B6", yellow: "#FACC15", green: "#A3E635", blue: "#22D3EE", purple: "#A78BFA", orange: "#FB923C" }, "#0B0D17"), stroke: 2.5, radius: 0.9, shadow: "glow",
    chip: "#141829", chipLine: "#2E3558", chipInk: "#E6E9FF", chipStroke: 1.6, chipR: 0.38, hl: "#22D3EE", hlInk: "#22D3EE", hlMode: "color", onInk: "#0B0D17", note: "#22D3EE", decor: "dots" },
  { id: "editorial", name: "Editorial", hint: "Magazine serif, red accent", dark: false, bg: "#F6F1E7", ink: "#171717", dim: "#6B6357", line: "#CFC6B6", font: "Georgia, 'Times New Roman', serif", head: "Didot, 'Bodoni 72', 'Playfair Display', Georgia, serif", hand: "Georgia, serif", headW: 700, wf: 1.02,
    hues: set((k) => ({ bg: ({ pink: "#F1DCD6", yellow: "#EFE3CC", green: "#E1E7D6", blue: "#DCE3EA", purple: "#E5DFEC", orange: "#F2E0D0" } as Record<HueKey, string>)[k], mid: "#2A2A2A", ink: "#C8102E" })), outline: "#2A2A2A", stroke: 1.4, radius: 0.12, shadow: "none",
    chip: "#FBF8F2", chipLine: "#2A2A2A", chipInk: "#171717", chipStroke: 1, chipR: 0.08, hl: "#C8102E", hlInk: "#171717", hlMode: "underline", onInk: "#FFFFFF", note: "#C8102E", decor: "none" },
  { id: "minimal", name: "Minimal", hint: "White, hairlines, one color", dark: false, bg: "#FFFFFF", ink: "#111111", dim: "#7A7A7A", line: "#E6E6E6", font: "'Helvetica Neue', Helvetica, Arial, sans-serif", head: "'Helvetica Neue', Helvetica, Arial, sans-serif", hand: "'Helvetica Neue', Helvetica, Arial, sans-serif", headW: 700, headTrack: -1, wf: 0.98,
    hues: set(() => ({ bg: "#F5F5F6", mid: "#E2E2E5", ink: "#111111" })), stroke: 1.5, radius: 0.35, shadow: "none",
    chip: "#FFFFFF", chipLine: "#DADADD", chipInk: "#222222", chipStroke: 1.2, chipR: 0.3, hlMode: "color", onInk: "#FFFFFF", decor: "none" },
  { id: "sketch", name: "Sketchbook", hint: "Hand-drawn, highlighter", dark: false, bg: "#FDFBF3", ink: "#262626", dim: "#5E5A50", line: "#262626", font: "Noteworthy, 'Marker Felt', 'Comic Sans MS', cursive", head: "'Marker Felt', 'Comic Sans MS', cursive", hand: "'Bradley Hand', 'Marker Felt', cursive", headW: 700, wf: 1.02,
    hues: set((k) => ({ bg: PASTEL[k].bg, mid: "#262626", ink: PASTEL[k].ink })), outline: "#262626", stroke: 2.6, radius: 0.7, shadow: "none", rough: true,
    chip: "#FFFFFF", chipLine: "#262626", chipInk: "#262626", chipStroke: 1.8, chipR: 0.3, hl: "#FFE45C", hlInk: "#262626", hlMode: "marker", onInk: "#FFFFFF", note: "#C2453B", decor: "paper" },
];
export const styleOf = (id?: string) => STYLES.find((s) => s.id === id) ?? STYLES[0]!;
/** Every color a style uses with this brand color: the only colors the illustrated version may use. */
export function paletteOf(id: string | undefined, accent = "#3d4ee6", brandColors?: string[]): string[] {
  const c = theme(styleOf(id), accent, "p", brandColors); const hs: HueKey[] = ["pink", "yellow", "green", "blue", "purple", "orange"];
  const all = [c.bg, c.ink, c.hl, c.dim, ...hs.flatMap((k) => { const h = c.hue(k); return [h.bg, h.mid, h.ink]; })];
  return [...new Set(all.filter((x) => /^#[0-9a-fA-F]{6}$/.test(x)).map((x) => x.toUpperCase()))];
}

type Theme = Style & { hl: string; hlInk: string; uid: string; hue: (k: HueKey) => Hue; note: string };
const Ctx = createContext<Theme | null>(null);
const useT = () => useContext(Ctx)!;
/** The brand's own colors as the six region colors: saturated brand colors only, each one's
 *  tints for regions, a mid tone for fills, the color itself for titles and badges. The style keeps shapes and finish. */
const saturated = (colors: string[]) => colors.filter((c) => /^#[0-9a-f]{6}$/i.test(c)).filter((c) => { const [r, g, b] = hex(c); const mx = Math.max(r, g, b), mn = Math.min(r, g, b); return mx > 40 && (mx - mn) / mx > 0.25; });
function brandHues(st: Style, colors: string[]): HueSet | null {
  const sat = saturated(colors);
  if (!sat.length) return null;
  const keys: HueKey[] = ["pink", "yellow", "green", "blue", "purple", "orange"];
  const one = (base: string, n: number): Hue => {
    const ink = lum(base) > 0.62 ? mix(base, "#000000", 0.45) : base;
    if (st.dark) return { bg: mix(base, st.bg, 0.82), mid: mix(base, "#FFFFFF", 0.1), ink: lum(base) < 0.35 ? mix(base, "#FFFFFF", 0.5) : base };
    if (st.id === "pop") return { bg: mix(base, "#FFFFFF", n < sat.length ? 0.25 : 0.55), mid: mix(base, "#FFFFFF", 0.25), ink: "#111111" };
    const bgT = 0.86 - Math.floor(n / sat.length) * 0.07;
    return { bg: mix(base, "#FFFFFF", bgT), mid: st.outline ? st.outline : mix(base, "#FFFFFF", 0.45), ink };
  };
  const out = {} as HueSet; keys.forEach((k, n) => { out[k] = one(sat[n % sat.length]!, n); }); return out;
}
function theme(st: Style, accent: string, uid: string, brandColors?: string[]): Theme {
  const ok = /^#[0-9a-f]{6}$/i.test(accent) ? accent : "#3d4ee6";
  const acc = st.dark && lum(ok) < 0.4 ? mix(ok, "#ffffff", 0.45) : ok;
  // On brand colors, a style's own fixed highlight (Editorial's red, Midnight's cyan) gives way to the brand's accent.
  const bAcc = brandColors?.length ? (() => { const sat = saturated(brandColors); const b = sat[1] ?? sat[0]; return b && st.dark && lum(b) < 0.4 ? mix(b, "#ffffff", 0.45) : b; })() : undefined;
  const hl = (st.hl && bAcc) || st.hl || acc; const hlInk = (st.hl && bAcc ? undefined : st.hlInk) ?? (st.hlMode === "marker" ? st.ink : st.hlMode === "pill" ? (lum(hl) > 0.6 ? "#111111" : "#FFFFFF") : st.hlMode === "color" ? hl : st.ink);
  const tint: Record<HueKey, number> = { pink: 0.95, yellow: 0.91, green: 0.87, blue: 0.83, purple: 0.79, orange: 0.75 };
  const fromBrand = brandColors?.length ? brandHues(st, brandColors) : null;
  const hues = fromBrand ?? (st.id === "minimal" ? set((k) => ({ bg: mix(acc, "#FFFFFF", tint[k]), mid: mix(acc, "#FFFFFF", tint[k] - 0.12), ink: acc })) : st.hues);
  return { ...st, hl, hlInk, uid, note: (fromBrand && bAcc ? (st.dark ? bAcc : hues.pink.ink) : st.note) ?? hues.pink.ink, hue: (k) => hues[k] };
}

// ---- text (SVG doesn't wrap, so we measure roughly; each style's fonts set a width factor) -----------------------------
let WF = 1, FB = SANS;
// The pages only draw these in the browser (after the saved state loads), so we can measure with the real fonts.
const ctx2d = typeof document !== "undefined" ? document.createElement("canvas").getContext("2d") : null;
function measure(s: string, size: number, weight: number, family: string): number | null {
  if (!ctx2d) return null; ctx2d.font = `${weight} ${size}px ${family}`; return ctx2d.measureText(s).width;
}
function est(s: string, size: number, bold = false) {
  const m = measure(s, size, bold ? 700 : 500, FB); if (m != null) return m;
  let w = 0;
  for (const ch of s) w += ch === " " ? 0.28 : /[iljtf.,:;'!|()[\]]/.test(ch) ? 0.3 : /[mwMW@]/.test(ch) ? 0.86 : /[A-Z]/.test(ch) ? 0.68 : /[0-9]/.test(ch) ? 0.58 : /[→←↓✓✕♻]/.test(ch) ? 0.9 : 0.54;
  return w * size * (bold ? 1.03 : 1) * WF;
}
function wrapW(s: string, maxW: number, size: number, bold = false, maxLines = 2): string[] {
  const out: string[] = []; let line = "";
  for (const w of s.trim().split(/\s+/).filter(Boolean)) { const next = line ? `${line} ${w}` : w; if (est(next, size, bold) > maxW && line) { out.push(line); line = w; } else line = next; }
  if (line) out.push(line);
  if (out.length > maxLines) { const k = out.slice(0, maxLines); k[maxLines - 1] = `${k[maxLines - 1]}…`; return k; }
  return out;
}
/** Lines that fit in `maxLines` at the largest size down to 70%: text shrinks before it is ever cut. */
function fit(s: string, maxW: number, size: number, bold: boolean, maxLines: number): { lines: string[]; size: number } {
  for (let z = size; z >= size * 0.7; z -= 1) { const l = wrapW(s, maxW, z, bold, 99); if (l.length <= maxLines) return { lines: l, size: z }; }
  const z = Math.round(size * 0.7); return { lines: wrapW(s, maxW, z, bold, maxLines), size: z };
}
type TP = { x: number; y: number; size: number; fill: string; w?: number; anchor?: "start" | "middle" | "end"; font?: "body" | "head" | "hand"; italic?: boolean; rot?: number };
function Tx({ x, y, size, fill, w = 500, anchor = "start", font = "body", italic, rot, lines, lh }: TP & { lines: string[]; lh?: number }) {
  const c = useT(); const ff = font === "hand" ? c.hand : font === "head" ? c.head : c.font;
  return <text x={x} y={y} fontSize={size} fontWeight={w} fill={fill} textAnchor={anchor} fontFamily={ff} fontStyle={italic || (font === "hand" && c.hand === c.font) ? "italic" : undefined} transform={rot ? `rotate(${rot} ${x} ${y})` : undefined}>{lines.map((l, i) => <tspan key={i} x={x} dy={i ? lh ?? size * 1.2 : 0}>{l}</tspan>)}</text>;
}

// ---- regions and shapes in the style --------------------------------------------------------------------------------
function fx(c: Theme) { return c.rough ? `url(#r${c.uid})` : c.shadow === "soft" ? `url(#s${c.uid})` : c.shadow === "glow" ? `url(#g${c.uid})` : undefined; }
/** A region: fill, outline, corner, shadow and roughness all come from the style. */
function S({ x, y, w, h, r = 24, hu, fill, stroke, sw, noShadow }: { x: number; y: number; w: number; h: number; r?: number; hu?: Hue; fill?: string; stroke?: string; sw?: number; noShadow?: boolean }) {
  const c = useT(); const rx = Math.min(r * c.radius, h / 2, w / 2); const f = fill ?? hu?.bg ?? c.chip; const st = stroke ?? c.outline ?? hu?.mid ?? c.line; const width = sw ?? c.stroke;
  return <g>
    {c.shadow === "hard" && !noShadow && <rect x={x + 8} y={y + 8} width={w} height={h} rx={rx} fill={c.shadowColor ?? "#111"} />}
    <rect x={x} y={y} width={w} height={h} rx={rx} fill={f} stroke={width ? st : "none"} strokeWidth={width} filter={noShadow && !c.rough ? undefined : fx(c)} />
  </g>;
}
/** Any other shape (arches, funnels, icebergs) in the style. */
function P({ d, hu, fill, stroke, sw, noShadow, opacity }: { d: string; hu?: Hue; fill?: string; stroke?: string; sw?: number; noShadow?: boolean; opacity?: number }) {
  const c = useT(); const f = fill ?? hu?.bg ?? c.chip; const st = stroke ?? c.outline ?? hu?.mid ?? c.line; const width = sw ?? c.stroke;
  return <g opacity={opacity}>
    {c.shadow === "hard" && !noShadow && <path d={d} fill={c.shadowColor ?? "#111"} transform="translate(8 8)" />}
    <path d={d} fill={f} stroke={width ? st : "none"} strokeWidth={width} strokeLinejoin="round" filter={noShadow && !c.rough ? undefined : fx(c)} />
  </g>;
}
/** A numbered or ticked badge on the hue's ink. */
function Badge({ cx, cy, r, hu, children, square }: { cx: number; cy: number; r: number; hu: Hue; children: ReactNode; square?: boolean }) {
  const c = useT(); const ring = c.id === "pop" ? "#111" : c.bg;
  return <g>{square ? <rect x={cx - r} y={cy - r} width={r * 2} height={r * 2} rx={r * 0.45 * Math.max(0.3, c.radius)} fill={hu.ink} stroke={ring} strokeWidth={c.id === "pop" ? 3 : 0} filter={c.rough ? `url(#r${c.uid})` : undefined} /> : <circle cx={cx} cy={cy} r={r} fill={hu.ink} stroke={ring} strokeWidth={c.id === "pop" ? 3 : 5} filter={c.rough ? `url(#r${c.uid})` : undefined} />}{children}</g>;
}

// ---- keyword boxes ------------------------------------------------------------------------------------------------
type ChipRows = { rows: { t: string; w: number }[][]; h: number; size: number };
function layChips(list: string[], maxW: number, size: number, maxRows = 2): ChipRows {
  const pad = size * 0.62, gap = size * 0.42, ch = size * 1.72; const rows: { t: string; w: number }[][] = []; let row: { t: string; w: number }[] = [], rw = 0;
  for (const raw of list) {
    let t = raw; let w = est(t, size) + pad * 2;
    while (w > maxW && t.length > 3) { t = `${t.slice(0, -2)}…`; w = est(t, size) + pad * 2; }
    if (row.length && rw + gap + w > maxW) { rows.push(row); row = []; rw = 0; }
    row.push({ t, w }); rw += (row.length > 1 ? gap : 0) + w;
  }
  if (row.length) rows.push(row);
  const kept = rows.slice(0, maxRows);
  return { rows: kept, h: kept.length ? kept.length * ch + (kept.length - 1) * gap : 0, size };
}
function Chips({ lay, x, y, maxW, align = "start", fill, line, ink }: { lay: ChipRows; x: number; y: number; maxW: number; align?: "start" | "center"; fill?: string; line?: string; ink?: string }) {
  const c = useT(); const { size } = lay; const gap = size * 0.42, ch = size * 1.72;
  return <g>{lay.rows.map((r, ri) => {
    const rw = r.reduce((a, k) => a + k.w, 0) + gap * (r.length - 1); let cx = align === "center" ? x + (maxW - rw) / 2 : x; const cy = y + ri * (ch + gap);
    return r.map((k, i) => { const el = <g key={`${ri}-${i}`}><rect x={cx} y={cy} width={k.w} height={ch} rx={size * c.chipR * 1.6} fill={fill ?? c.chip} stroke={line ?? c.chipLine} strokeWidth={c.chipStroke} filter={c.rough ? `url(#r${c.uid})` : undefined} /><text x={cx + k.w / 2} y={cy + ch / 2 + size * 0.35} fontSize={size} fontWeight={500} fill={ink ?? c.chipInk} textAnchor="middle" fontFamily={c.font}>{k.t}</text></g>; cx += k.w + gap; return el; });
  })}</g>;
}

// ---- headline with highlighted words --------------------------------------------------------------------------------
function Headline({ title, y0, onBottom }: { title: string; y0: number; onBottom?: (n: number) => void }) {
  const c = useT(); const lay = headLayout(title, c, y0); onBottom?.(lay.bottom);
  const { size } = lay; const sp = size * 0.3;
  return <>{lay.lines.map((runs, li) => {
    const tw = runs.reduce((a, r) => a + r.w, 0) + sp * (runs.length - 1); let x = W / 2 - tw / 2; const y = y0 + li * lay.lh;
    return <g key={li}>{runs.map((r, i) => {
      const at = x; x += r.w + sp; const pad = r.hl && (c.hlMode === "pill" || c.hlMode === "outline") ? size * 0.18 : 0;
      const deco = !r.hl ? null : c.hlMode === "pill" ? <rect x={at} y={y - size * 0.86} width={r.w} height={size * 1.12} rx={size * 0.2 * Math.max(0.4, c.radius)} fill={c.hl} />
        : c.hlMode === "outline" ? <rect x={at} y={y - size * 0.86} width={r.w} height={size * 1.12} fill="none" stroke={c.hl} strokeWidth={3} strokeDasharray="10 6" />
        : c.hlMode === "marker" ? <rect x={at - 6} y={y - size * 0.42} width={r.w + 12} height={size * 0.5} rx={6} fill={c.hl} opacity={0.85} transform={`rotate(-1.5 ${at + r.w / 2} ${y})`} />
        : c.hlMode === "underline" ? <rect x={at} y={y + size * 0.12} width={r.w} height={Math.max(6, size * 0.1)} fill={c.hl} filter={c.rough ? `url(#r${c.uid})` : undefined} /> : null;
      return <g key={i}>{deco}<text x={at + r.w / 2} y={y} fontSize={size} fontWeight={c.headW} fill={r.hl ? c.hlInk : c.ink} textAnchor="middle" fontFamily={c.head} letterSpacing={c.headTrack ?? -0.3} style={r.hl && c.shadow === "glow" ? { filter: `url(#g${c.uid})` } : undefined}>{r.t}</text>{pad ? null : null}</g>;
    })}</g>;
  })}</>;
}
function headLayout(title: string, c: Theme, y0: number) {
  const up = (s: string) => (c.headCase === "upper" ? s.toUpperCase() : s);
  const words: { t: string; hl: boolean }[] = []; let on = false;
  for (const raw of (title.trim() || "Your *headline*").split(/\s+/)) {
    const start = raw.startsWith("*"); const end = raw.length > 1 && raw.endsWith("*");
    if (start) on = true; words.push({ t: up(raw.replace(/\*/g, "")), hl: on }); if (end) on = false;
  }
  const hwf = c.headWf ?? 1; const m = (s: string, z: number) => (measure(s, z, c.headW, c.head) ?? est(s, z, true) * hwf) + (c.headTrack ?? -0.3) * s.length;
  const plain = words.map((w) => w.t).join(" ");
  const base = c.headCase === "upper" ? 60 : 66; const size = m(plain, base) > 1650 ? base - 10 : base; const maxW = IW - 20; const sp = size * 0.3; const pad = (hl: boolean) => (hl && (c.hlMode === "pill" || c.hlMode === "outline") ? size * 0.36 : 0);
  const lines: { t: string; hl: boolean; w: number }[][] = []; let cur: { t: string; hl: boolean; w: number }[] = [], cw = 0;
  for (const w of words) {
    const ww = m(w.t, size) + pad(w.hl);
    if (cur.length && cw + sp + ww > maxW) { lines.push(cur); cur = []; cw = 0; }
    const last = cur.at(-1);
    if (last && last.hl === w.hl) { last.t += ` ${w.t}`; last.w = m(last.t, size) + pad(w.hl); cw = cur.reduce((a, r) => a + r.w, 0) + sp * (cur.length - 1); }
    else { cur.push({ ...w, w: ww }); cw += (cur.length > 1 ? sp : 0) + ww; }
  }
  if (cur.length) lines.push(cur);
  const shown = lines.slice(0, 3); const lh = size * 1.18;
  return { lines: shown, size, lh, bottom: y0 + (shown.length - 1) * lh };
}

// ---- the page -------------------------------------------------------------------------------------------------------
export type ArtProps = { ig: Pick<Infographic, "title" | "format" | "points" | "cols" | "theme"> & { style?: string; colors?: "brand" | "style" }; name: string; role?: string; site?: string; accent?: string; width?: number; title?: string; style?: string;
  /** The brand's colors (Brand page): used for every region unless the infographic is set to the style's own colors. */ brandColors?: string[] };

export const InfographicArt = forwardRef<SVGSVGElement, ArtProps>(function InfographicArt({ ig, name, site, accent = "#3d4ee6", width = 400, title, style, brandColors }, ref) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const st = styleOf(style ?? ig.style ?? (ig.theme === "dark" ? "midnight" : "pastel"));
  const c = theme(st, accent, uid, ig.colors === "style" ? undefined : brandColors); WF = st.wf; FB = st.font;
  const head = headLayout(ig.title, c, 138);
  const by = `By ${name || "You"}`; const byW = est(by, 27) + 52; const byY = head.bottom + 70;
  const box: Box = { x: X, y: byY + 56, w: IW, h: 1262 - (byY + 56) };
  const pts = ig.points.filter((p) => p.text.trim() || p.b?.trim());
  return (
    <Ctx.Provider value={c}>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" viewBox={`0 0 ${W} ${H}`} width={width} height={(width * H) / W} role="img" aria-label={title ?? ig.title.replace(/\*/g, "")} style={{ display: "block", borderRadius: 6, boxShadow: "0 0 0 1px rgba(16,16,22,.08)", background: c.bg, flex: "none" }}>
        <Defs />
        <Backdrop />
        <Headline title={ig.title} y0={138} />
        <circle cx={W / 2 - byW / 2 + 20} cy={byY - 9} r={21} fill={c.hue("blue").ink === c.ink ? c.hl : c.dark ? c.hl : c.ink} />
        <text x={W / 2 - byW / 2 + 20} y={byY - 1} fontSize={22} fontWeight={700} fill={c.dark ? c.bg : "#FFFFFF"} textAnchor="middle" fontFamily={c.font}>{(name || "?")[0]!.toUpperCase()}</text>
        <text x={W / 2 - byW / 2 + 52} y={byY} fontSize={27} fontWeight={500} fill={c.dim} fontFamily={c.font} fontStyle="italic">{by}</text>
        {pts.length ? <Body format={ig.format} pts={pts} cols={ig.cols ?? []} b={box} c={c} /> : <Tx x={W / 2} y={box.y + box.h / 2} lines={["Your points go here"]} size={30} fill={c.dim} anchor="middle" />}
        <Tx x={X} y={1316} lines={["♻ Repost to help someone"]} size={21} fill={c.dim} />
        {site && <Tx x={W - X} y={1316} lines={[site.replace(/^https?:\/\//, "").replace(/\/$/, "")]} size={21} fill={c.dim} w={600} anchor="end" />}
      </svg>
    </Ctx.Provider>
  );
});

function Defs() {
  const c = useT(); const u = c.uid;
  return <defs>
    <filter id={`r${u}`} x="-5%" y="-5%" width="110%" height="110%"><feTurbulence type="fractalNoise" baseFrequency="0.035" numOctaves="2" seed="7" /><feDisplacementMap in="SourceGraphic" scale="5" /></filter>
    <filter id={`s${u}`} x="-10%" y="-10%" width="120%" height="130%"><feDropShadow dx="0" dy="10" stdDeviation="14" floodColor="#1B2350" floodOpacity="0.12" /></filter>
    <filter id={`g${u}`} x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="5" result="b" /><feMerge><feMergeNode in="b" /><feMergeNode in="SourceGraphic" /></feMerge></filter>
    <filter id={`n${u}`}><feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves="2" seed="3" /><feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 0.07 0" /></filter>
    <pattern id={`dots${u}`} width="28" height="28" patternUnits="userSpaceOnUse"><circle cx="2" cy="2" r="2" fill={c.dark ? "#FFFFFF" : "#111111"} fillOpacity={c.dark ? 0.08 : 0.07} /></pattern>
  </defs>;
}
function Backdrop() {
  const c = useT(); const u = c.uid;
  return <g>
    <rect width={W} height={H} fill={c.bg} />
    {c.decor === "dots" && <rect width={W} height={H} fill={`url(#dots${u})`} />}
    {c.decor === "paper" && <rect width={W} height={H} filter={`url(#n${u})`} opacity={0.6} />}
    {c.decor === "paper" && Array.from({ length: 30 }, (_, i) => <line key={i} x1={0} x2={W} y1={60 + i * 44} y2={60 + i * 44} stroke="#9CB8D9" strokeOpacity="0.18" strokeWidth="1.5" />)}
  </g>;
}

type Box = { x: number; y: number; w: number; h: number };
type BP = { pts: IgPoint[]; cols: string[]; b: Box; c: Theme };
const ORDER: HueKey[] = ["pink", "yellow", "green", "blue", "purple", "orange"];
const arrowHead = (x: number, y: number, dir: "r" | "u" | "d", s = 12) => dir === "r" ? `M${x - s} ${y - s * 0.7} L${x} ${y} L${x - s} ${y + s * 0.7}` : dir === "u" ? `M${x - s * 0.7} ${y + s} L${x} ${y} L${x + s * 0.7} ${y + s}` : `M${x - s * 0.7} ${y - s} L${x} ${y} L${x + s * 0.7} ${y - s}`;
/** Text color on a region: the style's ink, or white on a dark region. */
const inkOn = (c: Theme, fill: string) => (lum(fill) < 0.45 ? (c.dark ? c.ink : "#FFFFFF") : (c.dark && lum(fill) > 0.6 ? "#111111" : c.ink));

/** A title in the hue's color, unless that color is too close to the region (then the style's ink). */
/** A solid fill in the hue (bars, pyramid, circles): styles whose "mid" is the black outline get a deeper tint instead. */
const solid = (c: Theme, hu: Hue) => (lum(hu.mid) < 0.25 && !c.dark ? (c.id === "editorial" ? mix(hu.bg, "#3A3530", 0.22) : mix(hu.bg, hu.ink, 0.38)) : hu.mid);
const titleOn = (c: Theme, hu: Hue) => (Math.abs(lum(hu.ink) - lum(hu.bg)) < 0.32 ? inkOn(c, hu.bg) : hu.ink);

function Body(p: BP & { format: Infographic["format"] }) {
  WF = p.c.wf; FB = p.c.font;
  switch (p.format) {
    case "checklist": return <Checklist {...p} />;
    case "mistakes": return <DontDo {...p} />;
    case "comparison": return <Table {...p} />;
    case "beforeafter": return <GoalSteps {...p} />;
    case "framework": return <Matrix {...p} />;
    case "layers": return <Nested {...p} />;
    case "iceberg": return <Iceberg {...p} />;
    case "rings": return <Rings {...p} />;
    case "funnel": return <Funnel {...p} />;
    case "heatmap": return <Heat {...p} />;
    case "cards": return <Cards {...p} />;
    case "timeline": return <Timeline {...p} />;
    case "stairs": return <Stairs {...p} />;
    case "versus": return <Versus {...p} />;
    case "proscons": return <ProsCons {...p} />;
    case "pyramid": return <Pyramid {...p} />;
    case "stats": return <Stats {...p} />;
    case "bars": return <Bars {...p} />;
    case "spectrum": return <Spectrum {...p} />;
    case "cycle": return <Cycle {...p} />;
    case "venn": return <Venn {...p} />;
    default: return <Steps {...p} />;
  }
}

/** A dotted path down the middle; numbered stops; cards left and right; "Start here" as a note. */
function Steps({ pts, cols, b, c }: BP) {
  const n = pts.length, rh = b.h / n, cw = 410, sx = W / 2;
  const cys = pts.map((_, i) => b.y + rh * i + rh / 2);
  return <g>
    <line x1={sx} x2={sx} y1={cys[0]} y2={cys[n - 1]} stroke={c.dark ? c.line : c.outline ?? c.line} strokeWidth={c.id === "pop" ? 5 : 6} strokeDasharray={c.id === "pop" ? "0" : "2 14"} strokeLinecap="round" />
    {pts.map((pt, i) => {
      const hu = c.hue(ORDER[i % 6]!); const left = i % 2 === 0; const cy = cys[i]!;
      const { lines: tl, size: ts } = fit(pt.text, cw - 48, 35, true, 2); const lay = layChips(chipsOf(pt.b), cw - 48, 23, 2); const tlh = ts * 1.2;
      const inner = tl.length * tlh + (lay.h ? lay.h + 14 : 0); const ch = Math.min(rh - 24, Math.max(120, inner + 56)); const cx = left ? b.x : sx + 72; const y = cy - ch / 2; const ty = cy - inner / 2;
      return <g key={i}>
        <line x1={left ? cx + cw : sx + 30} x2={left ? sx - 30 : cx} y1={cy} y2={cy} stroke={c.outline ?? hu.mid} strokeWidth={c.id === "pop" ? 4 : 3} />
        <S x={cx} y={y} w={cw} h={ch} hu={hu} />
        <Tx x={cx + 26} y={ty + ts * 0.92} lines={tl} size={ts} lh={tlh} fill={inkOn(c, hu.bg)} w={700} />
        {lay.h > 0 && <Chips lay={lay} x={cx + 26} y={ty + tl.length * tlh + 14} maxW={cw - 48} />}
        <Badge cx={sx} cy={cy} r={30} hu={hu}><Tx x={sx} y={cy + 11} lines={[String(i + 1)]} size={30} fill={c.onInk} w={800} anchor="middle" font="head" /></Badge>
      </g>;
    })}
    {cols[0] && <Tx x={sx + 52} y={cys[0]! + 12} lines={[`← ${cols[0]}`]} size={36} fill={c.note} font="hand" w={700} rot={-5} />}
  </g>;
}

/** Rows with a big tick, keywords under each, and a soft number on the right. */
function Checklist({ pts, b, c }: BP) {
  const n = pts.length, gap = 18, rh = Math.min(170, (b.h - gap * (n - 1)) / n), used = n * rh + gap * (n - 1); const y0 = b.y + (b.h - used) / 2;
  return <g>{pts.map((pt, i) => {
    const hu = c.hue(ORDER[i % 6]!); const y = y0 + i * (rh + gap), cy = y + rh / 2; const lay = layChips(chipsOf(pt.b), IW - 260, 21, 1);
    const { lines: tl, size: ts } = fit(pt.text, IW - 260, 34, true, 1);
    return <g key={i}>
      <S x={b.x} y={y} w={IW} h={rh} r={26} hu={hu} />
      <Badge cx={b.x + 60} cy={cy} r={32} hu={hu} square><path d={`M${b.x + 45} ${cy} l12 12 l22 -25`} stroke={c.onInk} strokeWidth={7} fill="none" strokeLinecap="round" strokeLinejoin="round" /></Badge>
      <Tx x={b.x + 120} y={lay.h ? cy - 6 : cy + 12} lines={tl} size={ts} fill={inkOn(c, hu.bg)} w={700} />
      {lay.h > 0 && <Chips lay={lay} x={b.x + 120} y={cy + 8} maxW={IW - 260} />}
      <Tx x={b.x + IW - 30} y={cy + 24} lines={[String(i + 1).padStart(2, "0")]} size={68} fill={c.id === "pop" || c.id === "editorial" ? hu.ink : Math.abs(lum(hu.mid) - lum(hu.bg)) < 0.15 ? mix(hu.mid, c.ink, 0.35) : hu.mid} w={800} anchor="end" font="head" />
    </g>;
  })}</g>;
}

/** Two columns: what to stop and what to do instead, joined by an arrow. */
function DontDo({ pts, cols, b, c }: BP) {
  const cw = (IW - 80) / 2, x2 = b.x + cw + 80, pink = c.hue("pink"), green = c.hue("green");
  const n = pts.length, gap = 16, top = b.y + 96, rh = Math.min(150, (b.y + b.h - top - gap * (n - 1)) / n), used = n * rh + gap * (n - 1); const y0 = top + (b.y + b.h - top - used) / 2;
  const head = (x: number, t: string, hu: Hue) => <g><S x={x} y={b.y} w={cw} h={66} r={33} hu={hu} fill={hu.ink} stroke={c.outline ?? hu.ink} /><Tx x={x + cw / 2} y={b.y + 44} lines={[t]} size={30} fill={c.onInk} w={800} anchor="middle" font="head" /></g>;
  return <g>
    {head(b.x, `✕  ${cols[0] || "Stop"}`, pink)}{head(x2, `✓  ${cols[1] || "Start"}`, green)}
    {pts.map((pt, i) => {
      const y = y0 + i * (rh + gap), cy = y + rh / 2; const L = fit(pt.text, cw - 56, 30, true, 2), R = fit(pt.b ?? "", cw - 56, 30, true, 2);
      return <g key={i}>
        <S x={b.x} y={y} w={cw} h={rh} r={22} hu={pink} />
        <Tx x={b.x + cw / 2} y={cy + 10 - (L.lines.length - 1) * L.size * 0.6} lines={L.lines} lh={L.size * 1.2} size={L.size} fill={inkOn(c, pink.bg)} w={700} anchor="middle" />
        <Tx x={b.x + cw + 40} y={cy + 14} lines={["→"]} size={46} fill={c.dim} font="hand" anchor="middle" />
        <S x={x2} y={y} w={cw} h={rh} r={22} hu={green} />
        <Tx x={x2 + cw / 2} y={cy + 10 - (R.lines.length - 1) * R.size * 0.6} lines={R.lines} lh={R.size * 1.2} size={R.size} fill={inkOn(c, green.bg)} w={700} anchor="middle" />
      </g>;
    })}
  </g>;
}

/** A real table: row names on the left, two tinted columns, keywords in boxes. */
function Table({ pts, cols, b, c }: BP) {
  const lw = 200, colW = (IW - lw - 24) / 2, x1 = b.x + lw + 12, x2 = x1 + colW + 12, blue = c.hue("blue"), green = c.hue("green");
  const rows = pts.map((pt) => { const L = layChips(chipsOf(pt.b), colW - 32, 24, 3), R = layChips(chipsOf(pt.c), colW - 32, 24, 3); return { pt, L, R, h: Math.max(104, Math.max(L.h, R.h) + 44) }; });
  const total = rows.reduce((a, r) => a + r.h, 0); const scale = Math.min(1.7, (b.h - 92) / total);
  let y = b.y + 92;
  const headFill = (hu: Hue) => (c.id === "editorial" || c.id === "minimal" ? hu.ink : hu.mid);
  return <g>
    <S x={x1} y={b.y} w={colW} h={b.h} r={22} hu={blue} />
    <S x={x2} y={b.y} w={colW} h={b.h} r={22} hu={green} />
    <S x={x1} y={b.y} w={colW} h={76} r={22} hu={blue} fill={headFill(blue)} noShadow />
    <Tx x={x1 + colW / 2} y={b.y + 49} lines={wrapW(cols[0] || "A", colW - 30, 30, true, 1)} size={30} fill={inkOn(c, headFill(blue))} w={800} anchor="middle" font="head" />
    <S x={x2} y={b.y} w={colW} h={76} r={22} hu={green} fill={headFill(green)} noShadow />
    <Tx x={x2 + colW / 2} y={b.y + 49} lines={wrapW(cols[1] || "B", colW - 30, 30, true, 1)} size={30} fill={inkOn(c, headFill(green))} w={800} anchor="middle" font="head" />
    {rows.map((r, i) => {
      const h = r.h * scale, cy = y + h / 2; const ly = wrapW(r.pt.text, lw - 16, 29, true, 2); const top = y; y += h;
      return <g key={i}>
        {i > 0 && <line x1={b.x} x2={b.x + IW} y1={top} y2={top} stroke={c.line} strokeWidth={c.id === "pop" ? 3 : 2} strokeDasharray="6 8" />}
        <Tx x={b.x + 4} y={cy + 10 - (ly.length - 1) * 17} lines={ly} lh={34} size={29} fill={c.ink} w={700} />
        <Chips lay={r.L} x={x1 + 16} y={cy - r.L.h / 2} maxW={colW - 32} align="center" />
        <Chips lay={r.R} x={x2 + 16} y={cy - r.R.h / 2} maxW={colW - 32} align="center" />
      </g>;
    })}
  </g>;
}

/** "You don't need to [one big goal]" vs "You need to [small steps]" with captions under each. */
function GoalSteps({ pts, cols, b, c }: BP) {
  const cw = (IW - 56) / 2, x2 = b.x + cw + 56, top = b.y + 66, bottom = b.y + b.h - 112; const goal = pts[0]!, steps = pts.slice(1);
  const pink = c.hue("pink"); const gl = fit(goal.text, cw - 70, 38, true, 3); const sh: HueKey[] = ["blue", "green", "yellow", "orange", "pink"];
  const gap = 10, sh1 = (bottom - top - gap * Math.max(0, steps.length - 1)) / Math.max(1, steps.length);
  return <g>
    <Tx x={b.x + cw / 2} y={b.y + 38} lines={[cols[0] || "You don't need to"]} size={34} fill={c.ink} w={700} anchor="middle" font="head" />
    <Tx x={x2 + cw / 2} y={b.y + 38} lines={[cols[1] || "You need to"]} size={34} fill={c.ink} w={700} anchor="middle" font="head" />
    <S x={b.x} y={top} w={cw} h={bottom - top} r={26} hu={pink} />
    <Tx x={b.x + cw / 2} y={(top + bottom) / 2 + 13 - (gl.lines.length - 1) * gl.size * 0.6} lines={gl.lines} lh={gl.size * 1.2} size={gl.size} fill={inkOn(c, pink.bg)} w={800} anchor="middle" />
    {steps.map((s, i) => { const hu = c.hue(sh[i % 5]!); const y = top + i * (sh1 + gap); const F = fit(s.text, cw - 50, 29, true, 2); return <g key={i}><S x={x2} y={y} w={cw} h={sh1} r={20} hu={hu} /><Tx x={x2 + cw / 2} y={y + sh1 / 2 + 10 - (F.lines.length - 1) * F.size * 0.6} lines={F.lines} lh={F.size * 1.2} size={F.size} fill={inkOn(c, hu.bg)} w={600} anchor="middle" /></g>; })}
    <Tx x={b.x + cw / 2} y={bottom + 50} lines={wrapW(cols[2] || "", cw - 20, 28, false, 2)} lh={34} size={28} fill={c.dim} anchor="middle" />
    <Tx x={x2 + cw / 2} y={bottom + 50} lines={wrapW(cols[3] || "", cw - 20, 28, false, 2)} lh={34} size={28} fill={c.dim} anchor="middle" />
  </g>;
}

/** Four boxes on two axes, with a "Start here" stamp on the top-right box. */
function Matrix({ pts, cols, b, c }: BP) {
  const ax = b.x + 46, ay = b.y + b.h - 50, x0 = ax + 16, gw = b.x + IW - x0, gh = ay - 16 - b.y, qw = (gw - 16) / 2, qh = (gh - 16) / 2;
  const hs: HueKey[] = ["blue", "green", "purple", "yellow"];
  return <g>
    {pts.slice(0, 4).map((pt, i) => {
      const hu = c.hue(hs[i]!); const qx = x0 + (i % 2) * (qw + 16), qy = b.y + Math.floor(i / 2) * (qh + 16); const TF = fit(pt.text, qw - 60, 46, true, 2); const lay = layChips(chipsOf(pt.b), qw - 60, 25, 3); const blockH = TF.lines.length * TF.size * 1.17 + (lay.h ? lay.h + 18 : 0); const ty = qy + qh / 2 - blockH / 2;
      return <g key={i}><S x={qx} y={qy} w={qw} h={qh} r={26} hu={hu} />
        <Tx x={qx + qw / 2} y={ty + TF.size * 0.9} lines={TF.lines} lh={TF.size * 1.17} size={TF.size} fill={c.id === "pop" ? "#111" : titleOn(c, hu)} w={800} anchor="middle" font="head" />
        <Chips lay={lay} x={qx + 30} y={ty + TF.lines.length * TF.size * 1.17 + 18} maxW={qw - 60} align="center" /></g>;
    })}
    <line x1={ax} y1={ay} x2={ax} y2={b.y + 4} stroke={c.ink} strokeWidth={3} /><path d={arrowHead(ax, b.y + 2, "u")} stroke={c.ink} strokeWidth={3} fill="none" />
    <line x1={ax} y1={ay} x2={b.x + IW - 4} y2={ay} stroke={c.ink} strokeWidth={3} /><path d={arrowHead(b.x + IW - 2, ay, "r")} stroke={c.ink} strokeWidth={3} fill="none" />
    <Tx x={x0 + gw / 2} y={ay + 40} lines={[cols[0] ? `${cols[0]} →` : ""]} size={26} fill={c.dim} w={700} anchor="middle" />
    <Tx x={ax - 16} y={b.y + gh / 2} lines={[cols[1] ? `${cols[1]} →` : ""]} size={26} fill={c.dim} w={700} anchor="middle" rot={-90} />
    <g transform={`rotate(-8 ${x0 + gw - 70} ${b.y + 64})`}><circle cx={x0 + gw - 70} cy={b.y + 64} r={56} fill={c.bg} stroke={c.note} strokeWidth={3} /><Tx x={x0 + gw - 70} y={b.y + 58} lines={["Start", "here"]} lh={30} size={28} fill={c.note} font="hand" w={700} anchor="middle" /></g>
  </g>;
}

/** Boxes inside boxes, with a legend underneath. */
function Nested({ pts, b, c }: BP) {
  const n = pts.length, hs: HueKey[] = ["green", "yellow", "orange", "pink", "purple"]; const ah = b.h - 84;
  const band = Math.min(118, (ah - 240) / Math.max(1, n - 1) / 1.35), bandX = Math.min(band, (IW - 420) / (2 * Math.max(1, n - 1)));
  const legend = pts.map((pt, i) => `${i + 1}. ${pt.text}`); const lw = legend.map((t) => est(t, 21, true) + 44); const total = lw.reduce((a, w) => a + w, 0) + 18 * (n - 1); let lx = W / 2 - total / 2;
  return <g>
    {pts.map((pt, i) => {
      const hu = c.hue(hs[i % 5]!); const x = b.x + i * bandX, y = b.y + i * band, w = IW - 2 * i * bandX, h = ah - i * band * 1.35; const last = i === n - 1; const lab = c.id === "pop" ? "#111" : titleOn(c, hu);
      const label = wrapW(pt.text, last ? w - 80 : w * 0.42, last ? 40 : 28, true, 1)[0] ?? "";
      if (last) {
        const lay = layChips(chipsOf(pt.b), w - 70, 22, 3); const blockH = 52 + (lay.h ? lay.h + 18 : 0); const ty = y + h / 2 - blockH / 2;
        return <g key={i}><S x={x} y={y} w={w} h={h} r={26} hu={hu} />
          <Badge cx={x + 41} cy={y + 41} r={21} hu={hu} square><Tx x={x + 41} y={y + 50} lines={[String(i + 1)]} size={26} fill={c.onInk} w={800} anchor="middle" /></Badge>
          <Tx x={x + w / 2} y={ty + 40} lines={[label]} size={40} fill={lab} w={800} anchor="middle" font="head" />
          {lay.h > 0 && <Chips lay={lay} x={x + 35} y={ty + 60} maxW={w - 70} align="center" />}</g>;
      }
      const lw2 = est(label, 28, true); const room = w - 96 - lw2 - 40; const lay = layChips(chipsOf(pt.b), room, 22, 1);
      return <g key={i}><S x={x} y={y} w={w} h={h} r={28} hu={hu} noShadow={i > 0} />
        <Badge cx={x + 38} cy={y + 38} r={20} hu={hu} square><Tx x={x + 38} y={y + 47} lines={[String(i + 1)]} size={25} fill={c.onInk} w={800} anchor="middle" /></Badge>
        <Tx x={x + 72} y={y + 48} lines={[label]} size={28} fill={lab} w={800} font="head" />
        {lay.h > 0 && room > 80 && <Chips lay={lay} x={x + 72 + lw2 + 22} y={y + 19} maxW={room} />}</g>;
    })}
    {legend.map((t, i) => { const hu = c.hue(hs[i % 5]!); const x = lx; lx += lw[i]! + 18; return <g key={`l${i}`}><rect x={x} y={b.y + b.h - 44} width={26} height={26} rx={7} fill={c.id === "pop" ? hu.bg : solid(c, hu)} stroke={c.outline} strokeWidth={c.outline ? 2 : 0} /><Tx x={x + 36} y={b.y + b.h - 24} lines={[t]} size={21} fill={c.dim} w={600} /></g>; })}
  </g>;
}

/** Tip above the water, the bulk under it; levels marked with tags; notes on the left. */
function Iceberg({ pts, cols, b, c }: BP) {
  const cx = W / 2 + 70, wl = b.y + b.h * 0.34, tipW = IW * 0.6, bot = b.y + b.h + 8; const half = (y: number) => tipW / 2 + ((y - wl) / (bot - wl)) * (IW * 0.42 - tipW / 2);
  const top = pts[0]!, deep = pts.slice(1); const blue = c.hue("blue");
  const water: Partial<Record<StyleId, [string, string]>> = { pop: ["#74C0FC", "#1C7ED6"], editorial: ["#DCE3EA", "#5B7A99"], minimal: [mix(c.hl, "#FFFFFF", 0.88), mix(c.hl, "#FFFFFF", 0.35)], sketch: ["#DDEBFC", "#5B8FD6"] };
  const [g1, g2] = water[c.id] ?? (c.dark ? [mix(blue.mid, c.bg, 0.75), mix(blue.mid, c.bg, 0.92)] : ["#C3DFF7", "#2F6DB3"]);
  const tipLay = layChips(chipsOf(top.b), tipW * 0.72, 22, 2); const bandH = (bot - wl) / Math.max(1, deep.length);
  const tagFill = c.dark ? c.ink : "#1E1F24", tagInk = c.dark ? c.bg : "#FFFFFF";
  const tag = (x: number, y: number, t: string) => { const w = est(t, 22, true) + 28; return <g><rect x={x - w} y={y - 20} width={w} height={40} rx={10 * c.radius} fill={tagFill} /><Tx x={x - w / 2} y={y + 8} lines={[t]} size={22} fill={tagInk} w={700} anchor="middle" /></g>; };
  const tipD = `M${cx - tipW / 2} ${wl} L${cx - tipW * 0.2} ${wl - (wl - b.y) * 0.62} L${cx - tipW * 0.06} ${wl - (wl - b.y) * 0.52} L${cx + tipW * 0.08} ${wl - (wl - b.y) * 0.8} L${cx + tipW * 0.24} ${wl - (wl - b.y) * 0.58} L${cx + tipW / 2} ${wl} Z`;
  return <g>
    <defs><linearGradient id={`w${c.uid}`} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor={g1} /><stop offset="1" stopColor={g2} /></linearGradient></defs>
    <rect x={0} y={wl} width={W} height={1270 - wl} fill={`url(#w${c.uid})`} />
    <P d={tipD} fill={c.dark ? mix(c.ink, c.bg, 0.1) : "#FFFFFF"} stroke={c.outline ?? "#A9CDEE"} sw={Math.max(2.5, c.stroke)} />
    <P d={`M${cx - tipW / 2} ${wl} L${cx + tipW / 2} ${wl} L${cx + IW * 0.42} ${bot - 20} L${cx - IW * 0.42} ${bot - 20} Z`} fill="#FFFFFF" opacity={0.26} stroke="#FFFFFF" sw={2.5} noShadow />
    <Chips lay={tipLay} x={cx - tipW * 0.36} y={wl - 30 - tipLay.h} maxW={tipW * 0.72} align="center" fill="#FFFFFF" line={c.outline ?? "#C9DDF0"} ink="#1E1F24" />
    {tag(Math.min(W - 24, cx + tipW / 2 + 60), wl - 30, top.text)}
    <line x1={0} x2={W} y1={wl} y2={wl} stroke={c.dark ? c.dim : "#1E1F24"} strokeWidth={2.5} />
    {deep.map((pt, i) => {
      const y0 = wl + i * bandH, mid = y0 + bandH / 2; const w = half(mid) * 2 * 0.84; const lay = layChips(chipsOf(pt.b), w, 22, 3);
      return <g key={i}>
        {i > 0 && <line x1={cx - half(y0)} x2={cx + half(y0)} y1={y0} y2={y0} stroke="rgba(255,255,255,0.8)" strokeWidth={2.5} strokeDasharray="10 10" />}
        <Chips lay={lay} x={cx - w / 2} y={mid - lay.h / 2 + 10} maxW={w} align="center" fill="#FFFFFF" line={c.outline ?? "#FFFFFF"} ink="#1E1F24" />
        {tag(Math.min(W - 24, cx + half(y0 + 30) + 8), y0 + 34, pt.text)}
      </g>;
    })}
    {cols[0] && <Tx x={b.x} y={b.y + (wl - b.y) * 0.45} lines={wrapW(cols[0], 230, 32, false, 3)} lh={38} size={32} fill={c.note === c.ink ? c.ink : c.dark ? c.note : c.ink} font="hand" w={700} rot={-4} />}
    {cols[1] && <Tx x={b.x - 8} y={wl + 90} lines={wrapW(cols[1], 170, 30, false, 3)} lh={36} size={30} fill="#FFFFFF" font="hand" w={700} rot={-4} />}
  </g>;
}

/** Arches from a core: core first, each arch a part, its question in italics under the tag. */
function Rings({ pts, b, c }: BP) {
  const n = pts.length, cx = W / 2, base = b.y + b.h - 6, RX = IW / 2, RY = b.h - 20; const hs: HueKey[] = ["pink", "yellow", "green", "blue", "purple"];
  const rx = (i: number) => (RX * (i + 1)) / n, ry = (i: number) => (RY * (i + 1)) / n;
  return <g>
    {[...pts.keys()].reverse().map((i) => { const hu = c.hue(hs[i % 5]!); return <P key={`a${i}`} d={`M${cx - rx(i)} ${base} A ${rx(i)} ${ry(i)} 0 0 1 ${cx + rx(i)} ${base} Z`} hu={hu} noShadow={i !== n - 1} />; })}
    <line x1={b.x} x2={b.x + IW} y1={base} y2={base} stroke={c.ink} strokeWidth={3} />
    {pts.map((pt, i) => {
      const hu = c.hue(hs[i % 5]!); const inner = i ? ry(i - 1) : 0; const y = base - (inner + ry(i)) / 2 + (i ? 0 : 10); const t = `${i + 1} / ${pt.text}`; const tw = est(t, 26, true) + 36;
      const dy = (base - y) / ry(i); const halfW = rx(i) * Math.sqrt(Math.max(0, 1 - dy * dy));
      const q = wrapW(pt.b ?? "", Math.max(170, Math.min(640, 2 * halfW - 50)), 25, false, 2); const off = (q.length - 1) * 14;
      return <g key={i}><rect x={cx - tw / 2} y={y - 44 - off} width={tw} height={42} rx={21 * Math.max(0.3, c.radius)} fill={hu.ink} stroke={c.outline} strokeWidth={c.outline ? 2 : 0} /><Tx x={cx} y={y - 14 - off} lines={[t]} size={26} fill={c.onInk} w={700} anchor="middle" />
        {q[0] && <Tx x={cx} y={y + 24 - off} lines={q} lh={30} size={25} fill={inkOn(c, hu.bg)} w={600} italic anchor="middle" />}</g>;
    })}
    <Tx x={cx - rx(0) - 18} y={base - 22} lines={["Start here →"]} size={30} fill={c.note} font="hand" w={700} anchor="end" />
  </g>;
}

/** A sideways funnel: stages above with markers, the number inside, the drop between, and a note underneath. */
function Funnel({ pts, cols, b, c }: BP) {
  const n = pts.length, sw = IW / n, mid = b.y + b.h * 0.5, H0 = b.h * 0.56, H1 = b.h * 0.18; const hh = (k: number) => H0 - ((H0 - H1) * k) / n;
  const base = c.id === "minimal" ? c.hl : c.hue("pink").ink === c.ink ? c.hl : c.hue("pink").ink; const nums = pts.map((p) => Number((p.b ?? "").replace(/[^0-9.]/g, "")));
  return <g>
    {pts.map((pt, i) => {
      const x0 = b.x + i * sw, x1 = x0 + sw, h0 = hh(i), h1 = hh(i + 1); const fill = c.id === "pop" ? c.hue(ORDER[i % 6]!).bg : mix(base, c.bg, i * (0.62 / Math.max(1, n - 1))); const lab = wrapW(pt.text, sw - 14, 25, true, 2);
      const topY = mid - h0 / 2; const prev = nums[i - 1] ?? 0, cur = nums[i] ?? NaN;
      return <g key={i}>
        <P d={`M${x0} ${mid - h0 / 2} L${x1} ${mid - h1 / 2} L${x1} ${mid + h1 / 2} L${x0} ${mid + h0 / 2} Z`} fill={fill} stroke={c.outline ?? c.bg} sw={c.outline ? c.stroke : 4} noShadow={i > 0} />
        <Tx x={x0 + sw / 2} y={topY - 64 - (lab.length - 1) * 30} lines={lab} lh={30} size={25} fill={c.ink} w={700} anchor="middle" />
        <line x1={x0 + sw / 2} x2={x0 + sw / 2} y1={topY - 46} y2={mid - (h0 + h1) / 4 - 10} stroke={c.dim} strokeWidth={2.5} /><path d={arrowHead(x0 + sw / 2, mid - (h0 + h1) / 4 - 8, "d", 9)} stroke={c.dim} strokeWidth={2.5} fill="none" />
        <Tx x={x0 + sw / 2} y={mid + 20} lines={[pt.b ?? ""]} size={56} fill={lum(fill) < 0.6 ? "#FFFFFF" : "#111111"} w={800} anchor="middle" font="head" />
        {i > 0 && prev > 0 && !isNaN(cur) && <Tx x={x0} y={mid + h0 / 2 + 44} lines={[`−${Math.round((1 - cur / prev) * 100)}%`]} size={30} fill={c.note} font="hand" w={700} anchor="middle" />}
      </g>;
    })}
    {cols[0] && <g><line x1={b.x} x2={b.x + IW - 6} y1={mid + H0 / 2 + 92} y2={mid + H0 / 2 + 92} stroke={c.dim} strokeWidth={2.5} strokeDasharray="8 8" /><path d={arrowHead(b.x + IW - 4, mid + H0 / 2 + 92, "r", 10)} stroke={c.dim} strokeWidth={2.5} fill="none" />
      <Tx x={W / 2} y={mid + H0 / 2 + 142} lines={wrapW(cols[0], IW - 40, 34, false, 2)} lh={40} size={34} fill={c.note} font="hand" w={700} anchor="middle" /></g>}
  </g>;
}

/** A heat grid with a circle drawn around the hottest cell. */
function Heat({ pts, cols, b, c }: BP) {
  const cl = (cols.length ? cols : ["", "", "", "", ""]).slice(0, 5); const k = cl.length, lw = 190, gap = 10, cw = (IW - lw - gap * k) / k;
  const hot = c.id === "minimal" ? c.hl : c.hue("pink").ink === c.ink ? c.hl : c.hue("pink").ink;
  const scale = [mix(c.bg, c.ink, c.dark ? 0.1 : 0.06), mix(solid(c, c.hue("yellow")), c.bg, 0.25), mix(solid(c, c.hue("orange")), hot, 0.2), hot];
  const n = pts.length, ch = Math.min(132, (b.h - 60 - 110) / n - gap); const gy = b.y + 64; const used = n * (ch + gap);
  let best: [number, number] | null = null;
  pts.forEach((p, i) => p.vals?.forEach((v, j) => { if (v === 3 && !best) best = [i, j]; }));
  const cxOf = (j: number) => b.x + lw + gap + j * (cw + gap);
  const ring = (() => { if (!best) return null; const [i, j] = best as [number, number]; const ex = cxOf(j) + cw / 2, ey = gy + i * (ch + gap) + ch / 2; return <ellipse cx={ex} cy={ey} rx={cw / 2 + 16} ry={ch / 2 + 14} fill="none" stroke={c.note} strokeWidth={3.5} transform={`rotate(-6 ${ex} ${ey})`} />; })();
  const ly = gy + used + 50, sx = b.x + 70;
  return <g>
    {cl.map((t, j) => <g key={`h${j}`}><S x={cxOf(j)} y={b.y} w={cw} h={48} r={24} fill={mix(c.bg, c.ink, c.dark ? 0.14 : 0.08)} stroke={c.outline ?? "none"} sw={c.outline ? 2 : 0} noShadow /><Tx x={cxOf(j) + cw / 2} y={b.y + 33} lines={[t]} size={24} fill={c.ink} w={700} anchor="middle" /></g>)}
    {pts.map((pt, i) => {
      const y = gy + i * (ch + gap); const lab = wrapW(pt.text, lw - 20, 27, true, 2);
      return <g key={i}><Tx x={b.x} y={y + ch / 2 + 9 - (lab.length - 1) * 16} lines={lab} lh={32} size={27} fill={c.ink} w={700} />
        {cl.map((_, j) => <S key={j} x={cxOf(j)} y={y} w={cw} h={ch} r={16} fill={scale[pt.vals?.[j] ?? 0]} stroke={c.outline ?? "none"} sw={c.outline ? 2 : 0} noShadow />)}</g>;
    })}
    {ring}
    <Tx x={sx - 14} y={ly + 20} lines={["Low"]} size={22} fill={c.dim} w={600} anchor="end" />
    {scale.map((s, v) => <rect key={v} x={sx + v * 76} y={ly} width={66} height={28} rx={8 * c.radius} fill={s} stroke={c.outline} strokeWidth={c.outline ? 2 : 0} />)}
    <Tx x={sx + 4 * 76 + 4} y={ly + 20} lines={["High"]} size={22} fill={c.dim} w={600} />
    {ring && <g><ellipse cx={b.x + IW - 250} cy={ly + 12} rx={26} ry={18} fill="none" stroke={c.note} strokeWidth={3} transform={`rotate(-6 ${b.x + IW - 250} ${ly + 12})`} /><Tx x={b.x + IW - 214} y={ly + 22} lines={["the sweet spot"]} size={32} fill={c.note} font="hand" w={700} /></g>}
  </g>;
}

// ---- more core templates -------------------------------------------------------------------------------------------

/** Numbered cards, two by two: a big soft number, the tip, keywords. */
function Cards({ pts, b, c }: BP) {
  const n = pts.length, cols = 2, rows = Math.ceil(n / cols), gap = 22, cw = (IW - gap) / 2, ch = Math.min(300, (b.h - gap * (rows - 1)) / rows); const y0 = b.y + (b.h - (rows * ch + gap * (rows - 1))) / 2;
  return <g>{pts.map((pt, i) => {
    const hu = c.hue(ORDER[i % 6]!); const last = i === n - 1 && n % 2 === 1; const w = last ? IW : cw; const x = b.x + (last ? 0 : (i % 2) * (cw + gap)), y = y0 + Math.floor(i / 2) * (ch + gap);
    const T = fit(pt.text, w - 60, 36, true, 2); const lay = layChips(chipsOf(pt.b), w - 60, 22, 2);
    return <g key={i}><S x={x} y={y} w={w} h={ch} r={26} hu={hu} />
      <Tx x={x + 30} y={y + 78} lines={[String(i + 1).padStart(2, "0")]} size={64} fill={titleOn(c, hu)} w={800} font="head" />
      <Tx x={x + 30} y={y + 78 + 22 + T.size} lines={T.lines} lh={T.size * 1.18} size={T.size} fill={inkOn(c, hu.bg)} w={700} />
      {lay.h > 0 && <Chips lay={lay} x={x + 30} y={y + 78 + 34 + T.lines.length * T.size * 1.18} maxW={w - 60} />}
    </g>;
  })}</g>;
}

/** A horizontal line with numbered stops; cards above and below in turn, each with its "when" tag. */
function Timeline({ pts, b, c }: BP) {
  // Cards on the same side are two stops apart, so the card width sets the spacing: they never touch.
  const n = pts.length, ly = b.y + b.h / 2, cw = Math.min(400, (2 * IW - 24 * (n - 1)) / (n + 1)), step = n > 1 ? (IW - cw) / (n - 1) : 0;
  return <g>
    <line x1={b.x} x2={b.x + IW} y1={ly} y2={ly} stroke={c.outline ?? c.ink} strokeWidth={c.id === "pop" ? 6 : 4} strokeLinecap="round" />
    <path d={arrowHead(b.x + IW, ly, "r", 16)} stroke={c.outline ?? c.ink} strokeWidth={4} fill="none" />
    {pts.map((pt, i) => {
      const hu = c.hue(ORDER[i % 6]!); const cx = b.x + cw / 2 + step * i; const up = i % 2 === 0;
      const T = fit(pt.text, cw - 44, 36, true, 2); const lay = layChips(chipsOf(pt.c), cw - 44, 23, 2); const tag = pt.b?.trim();
      const ch = Math.max(170, 48 + (tag ? 58 : 0) + T.lines.length * T.size * 1.2 + (lay.h ? lay.h + 16 : 0)); const x = cx - cw / 2; const y = up ? ly - 90 - ch : ly + 90;
      let ty = y + 26;
      return <g key={i}>
        <line x1={cx} x2={cx} y1={up ? y + ch : ly + 30} y2={up ? ly - 30 : y} stroke={c.outline ?? hu.mid} strokeWidth={3} />
        <S x={x} y={y} w={cw} h={ch} r={22} hu={hu} />
        {tag && (() => { const tw = est(tag, 22, true) + 30; const el = <g><rect x={x + 22} y={ty} width={tw} height={38} rx={19 * Math.max(0.3, c.radius)} fill={hu.ink} /><Tx x={x + 22 + tw / 2} y={ty + 27} lines={[tag]} size={22} fill={c.onInk} w={700} anchor="middle" /></g>; ty += 54; return el; })()}
        <Tx x={x + 22} y={ty + T.size * 0.85} lines={T.lines} lh={T.size * 1.2} size={T.size} fill={inkOn(c, hu.bg)} w={700} />
        {lay.h > 0 && <Chips lay={lay} x={x + 22} y={ty + T.lines.length * T.size * 1.2 + 6} maxW={cw - 44} />}
        <Badge cx={cx} cy={ly} r={26} hu={hu}><Tx x={cx} y={ly + 9} lines={[String(i + 1)]} size={26} fill={c.onInk} w={800} anchor="middle" font="head" /></Badge>
      </g>;
    })}
  </g>;
}

/** Steps that climb to the right; the top one gets a flag and a note. */
function Stairs({ pts, cols, b, c }: BP) {
  const n = pts.length, sw = IW / n, base = b.y + b.h - 10, top = b.y + 110; const stepH = (base - top) / n;
  return <g>
    {pts.map((pt, i) => {
      const hu = c.hue(ORDER[i % 6]!); const x = b.x + i * sw, h = stepH * (i + 1), y = base - h;
      const T = fit(pt.text, sw - 30, 30, true, 2); const lay = layChips(chipsOf(pt.b), sw - 30, 20, 3);
      return <g key={i}><S x={x + 4} y={y} w={sw - 8} h={h} r={16} hu={hu} noShadow={i < n - 1} />
        <Tx x={x + sw / 2} y={y + 62} lines={[String(i + 1)]} size={52} fill={titleOn(c, hu)} w={800} anchor="middle" font="head" />
        <Tx x={x + sw / 2} y={y + 98 + T.size * 0.4} lines={T.lines} lh={T.size * 1.15} size={T.size} fill={inkOn(c, hu.bg)} w={700} anchor="middle" />
        {lay.h > 0 && h > 200 && <Chips lay={lay} x={x + 15} y={y + 110 + T.lines.length * T.size * 1.15} maxW={sw - 30} align="center" />}
      </g>;
    })}
    {(() => { const fx2 = b.x + IW - sw / 2, fy = base - stepH * n; return <g><line x1={fx2} x2={fx2} y1={fy} y2={fy - 92} stroke={c.ink} strokeWidth={4} /><path d={`M${fx2} ${fy - 92} l58 18 l-58 18 Z`} fill={c.hue("pink").ink} stroke={c.outline} strokeWidth={c.outline ? 2 : 0} />
      {cols[0] && <Tx x={fx2 - 24} y={fy - 60} lines={wrapW(cols[0], 300, 32, false, 2)} lh={36} size={32} fill={c.note} font="hand" w={700} anchor="end" rot={-4} />}</g>; })()}
  </g>;
}

/** Two sides head to head, a VS badge between them. */
function Versus({ pts, cols, b, c }: BP) {
  const gap = 24, cw = (IW - gap) / 2, L = c.hue("blue"), R = c.hue("orange"); const n = pts.length; const top = b.y + 120; const rh = (b.y + b.h - top - 20) / n;
  const side = (x: number, hu: Hue, name: string, items: string[]) => <g>
    <S x={x} y={b.y} w={cw} h={b.h} r={28} hu={hu} />
    <Tx x={x + cw / 2} y={b.y + 74} lines={fit(name, cw - 60, 46, true, 1).lines} size={fit(name, cw - 60, 46, true, 1).size} fill={titleOn(c, hu)} w={800} anchor="middle" font="head" />
    <line x1={x + 40} x2={x + cw - 40} y1={b.y + 104} y2={b.y + 104} stroke={c.outline ?? hu.mid} strokeWidth={2} />
    {items.map((t, i) => { const F = fit(t, cw - 110, 30, true, 2); const cy = top + rh * i + rh / 2; return <g key={i}><circle cx={x + 48} cy={cy} r={9} fill={hu.ink} /><Tx x={x + 74} y={cy + 10 - (F.lines.length - 1) * F.size * 0.6} lines={F.lines} lh={F.size * 1.2} size={F.size} fill={inkOn(c, hu.bg)} w={600} /></g>; })}
  </g>;
  return <g>
    {side(b.x, L, cols[0] || "A", pts.map((p) => p.text))}
    {side(b.x + cw + gap, R, cols[1] || "B", pts.map((p) => p.b ?? ""))}
    <Badge cx={W / 2} cy={b.y + 60} r={52} hu={{ bg: c.ink, mid: c.ink, ink: c.dark ? c.hl : c.ink }}><Tx x={W / 2} y={b.y + 74} lines={["VS"]} size={40} fill={c.dark ? c.bg : "#FFFFFF"} w={800} anchor="middle" font="head" /></Badge>
  </g>;
}

/** Pros on the left with ticks, cons on the right with crosses. */
function ProsCons({ pts, cols, b, c }: BP) {
  const gap = 24, cw = (IW - gap) / 2, G = c.hue("green"), P = c.hue("pink"); const n = pts.length; const top = b.y + 130; const rh = Math.min(170, (b.y + b.h - top - 20) / n);
  const side = (x: number, hu: Hue, name: string, items: string[], tick: boolean) => <g>
    <S x={x} y={b.y} w={cw} h={b.h} r={28} hu={hu} />
    <Badge cx={x + 66} cy={b.y + 64} r={34} hu={hu}>{tick ? <path d={`M${x + 50} ${b.y + 64} l11 11 l22 -24`} stroke={c.onInk} strokeWidth={7} fill="none" strokeLinecap="round" strokeLinejoin="round" /> : <path d={`M${x + 53} ${b.y + 51} l26 26 M${x + 79} ${b.y + 51} l-26 26`} stroke={c.onInk} strokeWidth={7} strokeLinecap="round" />}</Badge>
    <Tx x={x + 118} y={b.y + 80} lines={[name]} size={44} fill={titleOn(c, hu)} w={800} font="head" />
    {items.map((t, i) => { const F = fit(t, cw - 80, 31, true, 2); const y = top + rh * i; return <g key={i}><S x={x + 24} y={y} w={cw - 48} h={rh - 18} r={18} fill={c.chip} stroke={c.chipLine} sw={c.chipStroke} noShadow /><Tx x={x + 48} y={y + (rh - 18) / 2 + 10 - (F.lines.length - 1) * F.size * 0.6} lines={F.lines} lh={F.size * 1.2} size={F.size} fill={c.chipInk} w={600} /></g>; })}
  </g>;
  return <g>{side(b.x, G, cols[0] || "Pros", pts.map((p) => p.text), true)}{side(b.x + cw + gap, P, cols[1] || "Cons", pts.map((p) => p.b ?? ""), false)}</g>;
}

/** A pyramid cut into levels, top first; each level's keywords to the right with a leader line. */
function Pyramid({ pts, b, c }: BP) {
  const n = pts.length, pw = IW * 0.58, px = b.x, apexX = px + pw / 2, top = b.y + 10, base = b.y + b.h - 10, lh = (base - top) / n; const hs: HueKey[] = ["pink", "orange", "yellow", "green", "blue"];
  const half = (y: number) => ((y - top) / (base - top)) * (pw / 2);
  return <g>{pts.map((pt, i) => {
    const hu = c.hue(hs[i % 5]!); const y0 = top + i * lh, y1 = y0 + lh, mid = (y0 + y1) / 2; const T = fit(pt.text, Math.max(120, half(mid) * 2 - 40), 32, true, 1);
    const d = i === 0 ? `M${apexX} ${y0} L${apexX + half(y1)} ${y1} L${apexX - half(y1)} ${y1} Z` : `M${apexX - half(y0)} ${y0} L${apexX + half(y0)} ${y0} L${apexX + half(y1)} ${y1} L${apexX - half(y1)} ${y1} Z`;
    const lay = layChips(chipsOf(pt.b), IW - pw - 90, 22, 2); const ax = px + pw + 30;
    return <g key={i}><P d={d} hu={hu} fill={c.id === "pop" ? hu.bg : solid(c, hu)} noShadow={i < n - 1} />
      <Tx x={apexX} y={i === 0 ? y1 - 22 : mid + 11} lines={T.lines} size={i === 0 ? Math.min(T.size, 26) : T.size} fill={inkOn(c, c.id === "pop" ? hu.bg : solid(c, hu))} w={800} anchor="middle" font="head" />
      {lay.h > 0 && <><line x1={apexX + half(mid) + 12} x2={ax - 10} y1={mid} y2={mid} stroke={c.dim} strokeWidth={2} strokeDasharray="4 6" /><Chips lay={lay} x={ax} y={mid - lay.h / 2} maxW={IW - pw - 90} /></>}
    </g>;
  })}</g>;
}

/** A few big numbers, each with what it counts. */
function Stats({ pts, b, c }: BP) {
  const n = pts.length, cols = n <= 3 ? 1 : 2, rows = Math.ceil(n / cols), gap = 22, cw = (IW - gap * (cols - 1)) / cols, ch = Math.min(n <= 3 ? 260 : 330, (b.h - gap * (rows - 1)) / rows); const y0 = b.y + (b.h - (rows * ch + gap * (rows - 1))) / 2;
  return <g>{pts.map((pt, i) => {
    const hu = c.hue(ORDER[i % 6]!); const last = cols === 2 && i === n - 1 && n % 2 === 1; const w = last ? IW : cw; const x = b.x + (last ? 0 : (i % cols) * (cw + gap)), y = y0 + Math.floor(i / cols) * (ch + gap);
    const N = fit(pt.b ?? "", w - 60, cols === 1 ? 120 : 104, true, 1); const T = fit(pt.text, w - 60, 30, false, 2);
    const blockH = N.size * 0.8 + 26 + T.lines.length * T.size * 1.2; const ty = y + ch / 2 - blockH / 2;
    return <g key={i}><S x={x} y={y} w={w} h={ch} r={28} hu={hu} />
      <Tx x={x + w / 2} y={ty + N.size * 0.8} lines={N.lines} size={N.size} fill={titleOn(c, hu)} w={800} anchor="middle" font="head" />
      <Tx x={x + w / 2} y={ty + N.size * 0.8 + 26 + T.size * 0.85} lines={T.lines} lh={T.size * 1.2} size={T.size} fill={inkOn(c, hu.bg)} w={500} anchor="middle" />
    </g>;
  })}</g>;
}

/** Horizontal bars, longest first as written; the value at the end of each bar. */
function Bars({ pts, cols, b, c }: BP) {
  const n = pts.length, lw = 300, gap = 20, area = b.h - (cols[0] ? 70 : 0), bh = Math.min(110, (area - gap * (n - 1)) / n); const y0 = b.y + (area - (n * bh + gap * (n - 1))) / 2;
  const nums = pts.map((p) => Number((p.b ?? "").replace(/[^0-9.]/g, "")) || 0); const max = Math.max(1, ...nums); const bw = IW - lw - 120;
  return <g>
    {pts.map((pt, i) => {
      const hu = c.hue(ORDER[i % 6]!); const y = y0 + i * (bh + gap); const w = Math.max(24, (nums[i]! / max) * bw); const L = fit(pt.text, lw - 24, 28, true, 2);
      return <g key={i}><Tx x={b.x} y={y + bh / 2 + 10 - (L.lines.length - 1) * L.size * 0.6} lines={L.lines} lh={L.size * 1.2} size={L.size} fill={c.ink} w={700} />
        <S x={b.x + lw} y={y} w={w} h={bh} r={bh / 2.6} hu={hu} fill={c.id === "pop" ? hu.bg : solid(c, hu)} noShadow={i > 0} />
        <Tx x={b.x + lw + w + 18} y={y + bh / 2 + 16} lines={[pt.b ?? ""]} size={44} fill={titleOn(c, hu)} w={800} font="head" /></g>;
    })}
    {cols[0] && <Tx x={b.x} y={b.y + b.h - 10} lines={[cols[0]]} size={24} fill={c.dim} italic />}
  </g>;
}

/** A scale from one end to the other; items placed along it, above and below in turn. */
function Spectrum({ pts, cols, b, c }: BP) {
  const n = pts.length, ly = b.y + b.h / 2, x0 = b.x + 20, x1 = b.x + IW - 20, bh = 34; const lo = c.hue("green"), hi = c.hue("pink");
  return <g>
    <defs><linearGradient id={`sp${c.uid}`} x1="0" x2="1" y1="0" y2="0"><stop offset="0" stopColor={c.id === "pop" ? lo.bg : solid(c, lo)} /><stop offset="0.5" stopColor={c.id === "pop" ? c.hue("yellow").bg : solid(c, c.hue("yellow"))} /><stop offset="1" stopColor={c.id === "pop" ? hi.bg : hi.ink} /></linearGradient></defs>
    <S x={x0} y={ly - bh / 2} w={x1 - x0} h={bh} r={17} fill={`url(#sp${c.uid})`} stroke={c.outline ?? "none"} sw={c.outline ? c.stroke : 0} />
    <Tx x={x0} y={ly + bh / 2 + 52} lines={[cols[0] ? `← ${cols[0]}` : ""]} size={28} fill={c.note} font="hand" w={700} />
    <Tx x={x1} y={ly - bh / 2 - 32} lines={[cols[1] ? `${cols[1]} →` : ""]} size={28} fill={c.note} font="hand" w={700} anchor="end" />
    {pts.map((pt, i) => {
      const x = x0 + 70 + ((x1 - x0 - 140) * i) / Math.max(1, n - 1); const up = i % 2 === 0; const hu = c.hue(ORDER[i % 6]!); const cw = 230;
      const T = fit(pt.text, cw - 30, 30, true, 2); const lay = layChips(chipsOf(pt.b), cw - 30, 21, 2); const ch = 34 + T.lines.length * T.size * 1.2 + (lay.h ? lay.h + 12 : 0);
      const cx = Math.max(b.x, Math.min(b.x + IW - cw, x - cw / 2)); const y = up ? ly - bh / 2 - 110 - ch : ly + bh / 2 + 110;
      return <g key={i}><line x1={x} x2={x} y1={up ? y + ch : ly + bh / 2} y2={up ? ly - bh / 2 : y} stroke={c.outline ?? hu.ink} strokeWidth={3} />
        <circle cx={x} cy={ly} r={14} fill={c.bg} stroke={c.outline ?? hu.ink} strokeWidth={5} />
        <S x={cx} y={y} w={cw} h={ch} r={20} hu={hu} />
        <Tx x={cx + cw / 2} y={y + 22 + T.size * 0.85} lines={T.lines} lh={T.size * 1.2} size={T.size} fill={inkOn(c, hu.bg)} w={700} anchor="middle" />
        {lay.h > 0 && <Chips lay={lay} x={cx + 15} y={y + 28 + T.lines.length * T.size * 1.2} maxW={cw - 30} align="center" />}</g>;
    })}
  </g>;
}

/** Stages around a circle, joined by arrows; a note in the middle. */
function Cycle({ pts, cols, b, c }: BP) {
  const n = pts.length, cx = W / 2, cy = b.y + b.h / 2, R = Math.min(b.h / 2 - 130, IW / 2 - 150), nr = n <= 4 ? 128 : 112;
  const at = (i: number) => { const a = -Math.PI / 2 + (2 * Math.PI * i) / n; return [cx + R * Math.cos(a), cy + R * Math.sin(a)] as const; };
  return <g>
    <circle cx={cx} cy={cy} r={R} fill="none" stroke={c.outline ?? c.line} strokeWidth={c.id === "pop" ? 5 : 4} strokeDasharray={c.id === "pop" ? undefined : "4 12"} strokeLinecap="round" />
    {pts.map((_, i) => { const a = -Math.PI / 2 + (2 * Math.PI * (i + 0.5)) / n; const ax = cx + R * Math.cos(a), ay = cy + R * Math.sin(a); const deg = (a * 180) / Math.PI + 90; return <path key={`a${i}`} d={`M${ax - 13} ${ay - 12} L${ax + 9} ${ay} L${ax - 13} ${ay + 12}`} transform={`rotate(${deg - 90} ${ax} ${ay})`} stroke={c.outline ?? c.ink} strokeWidth={5} fill="none" strokeLinecap="round" strokeLinejoin="round" />; })}
    {pts.map((pt, i) => {
      const hu = c.hue(ORDER[i % 6]!); const [x, y] = at(i); const T = fit(pt.text, nr * 1.5, 30, true, 2); const lay = layChips(chipsOf(pt.b), nr * 1.55, 19, 2); const bh = T.lines.length * T.size * 1.15 + (lay.h ? lay.h + 10 : 0);
      return <g key={i}><S x={x - nr} y={y - nr} w={nr * 2} h={nr * 2} r={nr} hu={hu} />
        <Tx x={x} y={y - bh / 2 + T.size * 0.85} lines={T.lines} lh={T.size * 1.15} size={T.size} fill={inkOn(c, hu.bg)} w={800} anchor="middle" font="head" />
        {lay.h > 0 && <Chips lay={lay} x={x - nr * 0.775} y={y - bh / 2 + T.lines.length * T.size * 1.15 + 10} maxW={nr * 1.55} align="center" />}</g>;
    })}
    {cols[0] && <Tx x={cx} y={cy + 12} lines={wrapW(cols[0], R * 1.1, 34, false, 2)} lh={40} size={34} fill={c.note} font="hand" w={700} anchor="middle" />}
  </g>;
}

/** Two or three overlapping circles; the overlap named in the middle. */
function Venn({ pts, cols, b, c }: BP) {
  const n = Math.min(3, pts.length), cx = W / 2, cy = b.y + b.h / 2 + 10, r = n === 2 ? Math.min(300, b.h / 2 - 20) : Math.min(270, b.h / 2 - 60); const d = n === 2 ? r * 0.62 : r * 0.66;
  const centers = n === 2 ? [[cx - d, cy], [cx + d, cy]] : [[cx, cy - d * 0.82], [cx - d, cy + d * 0.55], [cx + d, cy + d * 0.55]];
  const labelAt = (i: number) => { const [x, y] = centers[i]!; const dx = x - cx, dy = y - (n === 2 ? cy : cy); const k = 0.55; return [x + dx * k, y + dy * k] as const; };
  return <g>
    {centers.map(([x, y], i) => { const hu = c.hue((["blue", "pink", "yellow"] as HueKey[])[i]!); return <g key={i}><circle cx={x} cy={y} r={r} fill={c.id === "pop" ? hu.bg : solid(c, hu)} fillOpacity={c.dark ? 0.35 : c.id === "pop" ? 0.72 : 0.55} stroke={c.outline ?? hu.ink} strokeWidth={Math.max(2, c.stroke)} filter={c.rough ? `url(#r${c.uid})` : c.shadow === "glow" ? `url(#g${c.uid})` : undefined} /></g>; })}
    {pts.slice(0, n).map((pt, i) => {
      const hu = c.hue((["blue", "pink", "yellow"] as HueKey[])[i]!); const [x, y] = labelAt(i); const T = fit(pt.text, r * 1.05, 34, true, 2); const lay = layChips(chipsOf(pt.b), r * 1.1, 20, 2);
      return <g key={i}><Tx x={x} y={y - (lay.h ? lay.h / 2 : 0) + T.size * 0.3} lines={T.lines} lh={T.size * 1.15} size={T.size} fill={c.dark ? c.ink : titleOn(c, { ...hu, bg: mix(solid(c, hu), c.bg, 0.4) })} w={800} anchor="middle" font="head" />
        {lay.h > 0 && <Chips lay={lay} x={x - r * 0.55} y={y + T.lines.length * T.size * 1.15 - lay.h / 2 + 4} maxW={r * 1.1} align="center" />}</g>;
    })}
    {cols[0] && (() => { const tw = est(cols[0], 30, true) + 40; return <g><rect x={cx - tw / 2} y={cy + (n === 2 ? -24 : 0) - 24} width={tw} height={50} rx={25 * Math.max(0.3, c.radius)} fill={c.ink} /><Tx x={cx} y={cy + (n === 2 ? -24 : 0) + 11} lines={[cols[0]]} size={30} fill={c.dark ? c.bg : "#FFFFFF"} w={800} anchor="middle" font="head" /></g>; })()}
  </g>;
}

// ---- carousel slides -----------------------------------------------------------------------------------------------

/** One carousel slide in the style: a header with the name and slide number, then the cover, a point or the closing. */
export const CarouselSlide = forwardRef<SVGSVGElement, { slide: SlideSpec; ig: ArtProps["ig"]; name: string; site?: string; accent?: string; brandColors?: string[]; width?: number; style?: string }>(function CarouselSlide({ slide, ig, name, site, accent = "#3d4ee6", brandColors, width = 300, style }, ref) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const st = styleOf(style ?? ig.style ?? (ig.theme === "dark" ? "midnight" : "pastel"));
  const c = theme(st, accent, uid, ig.colors === "style" ? undefined : brandColors); WF = st.wf; FB = st.font;
  const hu = c.hue(ORDER[(slide.n - 1) % 6]!);
  return (
    <Ctx.Provider value={c}>
      <svg ref={ref} xmlns="http://www.w3.org/2000/svg" viewBox={`0 0 ${W} ${H}`} width={width} height={(width * H) / W} role="img" aria-label={`Slide ${slide.n} of ${slide.of}`} style={{ display: "block", borderRadius: 6, boxShadow: "0 0 0 1px rgba(16,16,22,.08)", background: c.bg, flex: "none" }}>
        <Defs /><Backdrop />
        <circle cx={X + 22} cy={86} r={22} fill={c.dark ? c.hl : c.ink} />
        <text x={X + 22} y={94} fontSize={22} fontWeight={700} fill={c.dark ? c.bg : "#FFFFFF"} textAnchor="middle" fontFamily={c.font}>{(name || "?")[0]!.toUpperCase()}</text>
        <Tx x={X + 58} y={95} lines={[name || "You"]} size={26} fill={c.ink} w={600} />
        <Tx x={W - X} y={95} lines={[`${slide.n}/${slide.of}`]} size={26} fill={c.dim} w={600} anchor="end" />
        <line x1={X} x2={W - X} y1={130} y2={130} stroke={c.line} strokeWidth={2} />
        {slide.role === "cover" && <>
          <Headline title={slide.title ?? ig.title} y0={460} />
          <S x={X + 120} y={980} w={IW - 240} h={110} r={55} hu={c.hue("pink")} fill={c.hl} stroke={c.outline ?? c.hl} />
          <Tx x={W / 2} y={1050} lines={[slide.lines?.[0] ?? "Swipe →"]} size={40} fill={c.hlMode === "pill" || c.hlMode === "marker" ? (lum(c.hl) > 0.6 ? "#111111" : "#FFFFFF") : c.bg} w={800} anchor="middle" font="head" />
        </>}
        {slide.role === "point" && (() => {
          const T = fit(slide.text ?? "", IW - 160, 76, true, 4); const lay = layChips(slide.chips ?? [], IW - 160, 32, 3);
          const blockH = 200 + T.lines.length * T.size * 1.16 + (lay.h ? lay.h + 50 : 0); const top = 170 + (1100 - 170 - blockH) / 2;
          return <g>
            <S x={X} y={top - 40} w={IW} h={blockH + 80} r={40} hu={hu} />
            <Badge cx={X + 120} cy={top + 80} r={64} hu={hu}><Tx x={X + 120} y={top + 104} lines={[slide.num ?? String(slide.n - 1)]} size={66} fill={c.onInk} w={800} anchor="middle" font="head" /></Badge>
            <Tx x={X + 80} y={top + 200 + T.size * 0.85} lines={T.lines} lh={T.size * 1.16} size={T.size} fill={inkOn(c, hu.bg)} w={800} font="head" />
            {lay.h > 0 && <Chips lay={lay} x={X + 80} y={top + 200 + T.lines.length * T.size * 1.16 + 40} maxW={IW - 160} />}
          </g>;
        })()}
        {slide.role === "closing" && <>
          <Tx x={W / 2} y={560} lines={[slide.lines?.[0] ?? "Save this for later"]} size={84} fill={c.ink} w={800} anchor="middle" font="head" />
          <Tx x={W / 2} y={680} lines={[slide.lines?.[1] ?? `Follow ${name} for more`]} size={42} fill={c.dim} w={500} anchor="middle" />
          <S x={X + 160} y={800} w={IW - 320} h={110} r={55} hu={c.hue("green")} fill={c.hl} stroke={c.outline ?? c.hl} />
          <Tx x={W / 2} y={870} lines={["♻ Repost to help someone"]} size={38} fill={c.hlMode === "pill" || c.hlMode === "marker" ? (lum(c.hl) > 0.6 ? "#111111" : "#FFFFFF") : c.bg} w={800} anchor="middle" />
        </>}
        {slide.role !== "closing" && slide.n < slide.of && <Tx x={W - X} y={1300} lines={["Swipe →"]} size={30} fill={c.note} font="hand" w={700} anchor="end" />}
        {site && <Tx x={X} y={1300} lines={[site.replace(/^https?:\/\//, "").replace(/\/$/, "")]} size={22} fill={c.dim} w={600} />}
      </svg>
    </Ctx.Provider>
  );
});
