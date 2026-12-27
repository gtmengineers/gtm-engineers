"use client";
// Data pieces inside the page kit: a metrics strip, dense sortable tables (`dt ah`), a site icon on every domain, a
// strength ring, sparklines in traffic cells, green/red deltas and inline bars. Same tokens as the rest of the app.
import { useMemo, useState, type ReactNode } from "react";
import { fmt } from "./shell";

/** The site's own icon, so a list of domains reads at a glance. */
// The demo's made-up companies (Outbound's stand-in data, ABM's committees, the demo visitors) have no real site icon.
// Each gets a generated mark instead: a rounded tile in a
// color from a hash of the domain, a simple shape and the initials. No real brands, and no request to the icon service
// (so the console stays free of 404s). Real domains keep their real favicon; one that fails falls back to
// the letter tile.
// The rule lives in lib/logo.ts (the landing page builder's logo tiles use it too).
import { DEMO_A, DEMO_B, faviconUrl, isDemoDomain } from "@/lib/logo";
export { isDemoDomain };
const failed = new Set<string>();
function hash(s: string) { let x = 2166136261; for (let i = 0; i < s.length; i++) { x ^= s.charCodeAt(i); x = Math.imul(x, 16777619); } return x >>> 0; }
// Calm, distinct tile colors that hold white text (WCAG AA at 11px bold).
const TILE = ["#3d4ee6", "#0f8a5f", "#c2410c", "#7c3aed", "#0e7490", "#be185d", "#4d7c0f", "#a16207", "#1d4ed8", "#9f1239", "#047857", "#6d28d9"];
/** "Copper Logistics" → "CL"; a domain → its first two letters. */
const initialsOf = (domain: string, name?: string) => {
  const n = (name ?? "").trim();
  if (n) { const w = n.split(/\s+/).filter((x) => /[a-z0-9]/i.test(x)); return (w.length > 1 ? w[0]![0]! + w[1]![0]! : n.slice(0, 2)).toUpperCase(); }
  const base = domain.replace(/^www\./, "").split(".")[0] ?? "?";
  const m = base.match(new RegExp(`^(${DEMO_A})(${DEMO_B})$`));
  return (m ? m[1]![0]! + m[2]![0]! : base.slice(0, 2)).toUpperCase();
};
/** A generated logo for a made-up company: deterministic per domain. */
export function DemoLogo({ domain, name, size = 16 }: { domain: string; name?: string; size?: number }) {
  const x = hash(domain.replace(/^www\./, "").toLowerCase());
  const bg = TILE[x % TILE.length]!; const shape = (x >>> 4) % 5; const ini = initialsOf(domain, name);
  const big = size >= 24; const r = Math.max(3, Math.round(size * 0.24));
  return (
    <svg className="fav demologo" width={size} height={size} viewBox="0 0 32 32" role="img" aria-label={`${name ?? domain} logo`}>
      <rect width="32" height="32" rx={(r * 32) / size} fill={bg} />
      {shape === 0 && <circle cx="26" cy="6" r="9" fill="#fff" opacity=".18" />}
      {shape === 1 && <path d="M0 32 L32 14 L32 32 Z" fill="#fff" opacity=".16" />}
      {shape === 2 && <rect x="19" y="-6" width="16" height="16" transform="rotate(45 27 2)" fill="#fff" opacity=".18" />}
      {shape === 3 && <path d="M0 24 h32 v3 h-32 Z M0 29 h32 v3 h-32 Z" fill="#fff" opacity=".2" />}
      {shape === 4 && <circle cx="4" cy="30" r="12" fill="none" stroke="#fff" strokeWidth="3" opacity=".22" />}
      <text x="16" y="16" dy=".36em" textAnchor="middle" fill="#fff" fontFamily="inherit" fontWeight="700" fontSize={big ? 13 : ini.length > 1 ? 14 : 17} letterSpacing="-.3">{size < 14 ? ini[0] : ini}</text>
    </svg>
  );
}
export function Favicon({ domain, size = 16, name }: { domain: string; size?: number; name?: string }) {
  const [bad, setBad] = useState(() => failed.has(domain));
  if (isDemoDomain(domain)) return <DemoLogo domain={domain} name={name} size={size} />;
  if (bad) return <span className="fav favletter" style={{ width: size, height: size, fontSize: Math.max(10, Math.round(size * 0.6)) }} aria-hidden>{(domain.replace(/^www\./, "")[0] ?? "?").toUpperCase()}</span>;
  // eslint-disable-next-line @next/next/no-img-element
  return <img className="fav" src={faviconUrl(domain)} width={size} height={size} alt="" loading="lazy" onError={() => { failed.add(domain); setBad(true); }} />;
}

/** Strength 0–100 as a small ring with the number. */
export function Ring({ n, size = 30 }: { n: number; size?: number }) {
  const r = size / 2 - 2.5, c = 2 * Math.PI * r;
  const tone = n >= 70 ? "var(--ok)" : n >= 40 ? "var(--amber)" : "var(--er)";
  return (
    <span className="ringn" style={{ width: size, height: size }} title={`Strength ${n} of 100, from the sites linking to it`}>
      <svg width={size} height={size}><circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="var(--n150)" strokeWidth={3} /><circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke={tone} strokeWidth={3} strokeDasharray={`${(c * n) / 100} ${c}`} strokeLinecap="round" transform={`rotate(-90 ${size / 2} ${size / 2})`} /></svg>
      <b style={{ fontSize: size > 34 ? 14 : 11 }}>{n}</b>
    </span>
  );
}

export function Spark({ data, w = 64, h = 20, tone = "var(--acc)" }: { data: number[]; w?: number; h?: number; tone?: string }) {
  const max = Math.max(...data), min = Math.min(...data);
  const pts = data.map((v, i) => `${(i * w) / (data.length - 1)},${h - 2 - ((v - min) / Math.max(1, max - min)) * (h - 4)}`).join(" ");
  return <svg className="spark" width={w} height={h} viewBox={`0 0 ${w} ${h}`}><polyline points={pts} fill="none" stroke={tone} strokeWidth={1.5} strokeLinejoin="round" strokeLinecap="round" /></svg>;
}

/** Change as a small green/red number. `better: "down"` for positions, where lower is better. */
/** One rule everywhere: ▲ green = better, ▼ red = worse, where "better" depends on the metric (a position or a
 *  cost going down is better), so a position going from #9 to #6 reads ▲3. `signed` adds the raw direction for
 *  metrics where "down is good" isn't obvious (a cost that rose 19% reads ▼ +19%), and every delta says it in its hover. */
export function Delta({ n, pct, better = "up", signed }: { n: number; pct?: boolean; better?: "up" | "down"; signed?: boolean }) {
  if (!n) return <span className="delta" title="No change">–</span>;
  const good = better === "up" ? n > 0 : n < 0;
  const v = pct ? `${Math.abs(n)}%` : fmt(Math.abs(n));
  return <span className={`delta ${good ? "good" : "bad"}`} title={`${good ? "Better" : "Worse"}: ${n > 0 ? "up" : "down"} ${v}`}>{good ? "▲" : "▼"}{signed ? (n > 0 ? "+" : "−") : ""}{v}</span>;
}

/** A number with a thin bar under it, scaled to the column's largest value. */
export function Bar({ v, max, label }: { v: number; max: number; label?: ReactNode }) {
  return <span className="cbar"><span>{label ?? fmt(v)}</span><i><b style={{ width: `${Math.max(2, Math.round((v / Math.max(1, max)) * 100))}%` }} /></i></span>;
}

/** Overview strip: one row of metrics separated by hairlines, each with its change or a comparison line. */
export function MetricStrip({ items }: { items: { label: ReactNode; value: ReactNode; sub?: ReactNode; spark?: number[] }[] }) {
  return <div className="mstrip">{items.map((m, i) => <div key={i} className="mcell"><span className="ml">{m.label}</span><span className="mv">{m.value}{m.spark && <Spark data={m.spark} w={56} h={18} />}</span>{m.sub && <span className="ms">{m.sub}</span>}</div>)}</div>;
}

/** Sortable table state: click a header to sort by it, click again to flip. */
export function useSort<T>(rows: T[], init: keyof T, dir: 1 | -1 = -1) {
  const [key, setKey] = useState<keyof T>(init); const [d, setD] = useState<1 | -1>(dir);
  const sorted = useMemo(() => [...rows].sort((a, b) => { const x = a[key] as unknown, y = b[key] as unknown; return (typeof x === "number" && typeof y === "number" ? x - y : String(x ?? "").localeCompare(String(y ?? ""))) * d; }), [rows, key, d]);
  const Th = ({ k, children, num, tip }: { k: keyof T; children: ReactNode; num?: boolean; tip?: string }) => (
    // Sortable by keyboard too, and screen readers hear the sort; one arrow style, the active one darker.
    <th className={`sort ${num ? "num" : ""} ${key === k ? "on" : ""}`} title={tip} tabIndex={0} aria-sort={key === k ? (d === -1 ? "descending" : "ascending") : "none"}
      onClick={() => { if (key === k) setD(d === 1 ? -1 : 1); else { setKey(k); setD(num ? -1 : 1); } }}
      onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); if (key === k) setD(d === 1 ? -1 : 1); else { setKey(k); setD(num ? -1 : 1); } } }}>
      {children}<span className="arr" aria-hidden>{key === k ? (d === -1 ? "↓" : "↑") : "↕"}</span>
    </th>
  );
  return { sorted, Th };
}
