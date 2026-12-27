"use client";
// Small SVG charts shared by Competitors and Performance.
import { fmt } from "./shell";

export function TrafficChart({ data, other, h = 240, w = 1200 }: { data: { month: string; traffic: number }[]; other?: { month: string; traffic: number }[]; h?: number; w?: number }) {
  // Three labeled gridlines, the theme's accent for them and a solid gray line for you.
  const W = w, H = h, L = 52, R = 16, T = 12, B = 24;
  const top = niceMax(Math.max(...data.map((d) => d.traffic), ...(other ?? []).map((d) => d.traffic), 1));
  const x = (i: number, n: number) => L + (i * (W - L - R)) / Math.max(1, n - 1);
  const y = (v: number) => T + (1 - v / top) * (H - T - B);
  const pts = (arr: { traffic: number }[]) => arr.map((d, i) => `${x(i, arr.length)},${y(d.traffic)}`).join(" ");
  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: "100%", height: "auto", display: "block" }}>
      {[0, 0.5, 1].map((f) => <g key={f}><line x1={L} x2={W - R} y1={y(top * f)} y2={y(top * f)} stroke="var(--n150)" /><text x={L - 8} y={y(top * f) + 4} fontSize={11} textAnchor="end" fill="var(--n500)">{fmt(Math.round(top * f))}</text></g>)}
      <polygon points={`${L},${H - B} ${pts(data)} ${W - R},${H - B}`} fill="var(--acc)" fillOpacity={0.1} />
      <polyline points={pts(data)} fill="none" stroke="var(--acc)" strokeWidth={2} strokeLinejoin="round" />
      {other && <polyline points={pts(other)} fill="none" stroke="var(--n500)" strokeWidth={1.5} strokeLinejoin="round" />}
      {data.map((d, i) => <text key={d.month} x={x(i, data.length)} y={H - 6} fontSize={11} textAnchor="middle" fill="var(--n500)">{d.month}</text>)}
    </svg>
  );
}
/** A round axis top: 1, 2, 2.5 or 5 times a power of ten. */
function niceMax(v: number) { const p = 10 ** Math.floor(Math.log10(v)); const m = v / p; return (m <= 1 ? 1 : m <= 2 ? 2 : m <= 2.5 ? 2.5 : m <= 5 ? 5 : 10) * p; }
