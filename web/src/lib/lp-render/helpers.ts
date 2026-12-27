// Landing page renderer (lib/lp-render.ts): escaping, safe links and URLs, fonts, colors and contrast, initials.
import { stripHL } from "../abm-lp-tags";
import type { Brand, RenderVersion } from "./types";

// ---- helpers -----------------------------------------------------------------------------------------------------------------
export const esc = (s: unknown) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
export const link = (s: unknown, d = "#") => { const v = stripHL(String(s ?? "")).trim(); return /^(https?:\/\/[^\s"'<>]+|mailto:[^\s"'<>@]+@[^\s"'<>]+|tel:\+?[0-9().;=-]+|#[\w-]*|\/[^\s"'<>]*)$/i.test(v) ? v : d; };
// An https link, or the company's own uploaded picture (a path the app serves; published pages get our address in front).
export const httpsUrl = (s: unknown) => { const v = stripHL(String(s ?? "")).trim(); return /^https:\/\/[^\s"'<>]+$/i.test(v) || /^\/api\/lp\/share\/[a-zA-Z0-9_-]{1,64}\/up-[a-z0-9]{8,40}\.(png|jpg|webp)$/.test(v) ? v : ""; };
export const hex = (c: string | undefined, d: string) => (/^#[0-9a-f]{6}$/i.test(String(c ?? "")) ? c!.toLowerCase() : d);
export const fontOk = (f: string | undefined) => (/^[A-Za-z0-9 ]{2,40}$/.test(String(f ?? "")) ? f! : "Inter");
export const lines = (s: string | undefined) => String(s ?? "").split("\n").map((x) => x.trim()).filter(Boolean);
export const cells = (s: string) => s.split("|").map((x) => x.trim());
/** `c` mixed toward `to` keeping `k` of `c`. */
export function tint(c: string, k: number, to = "#ffffff") {
  const p = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const a = p(c), b = p(to);
  return `#${a.map((x, i) => Math.round(x * k + b[i]! * (1 - k)).toString(16).padStart(2, "0")).join("")}`;
}
/** WCAG relative luminance and contrast. */
const lum = (c: string) => { const [r, g, b] = [1, 3, 5].map((i) => { const v = parseInt(c.slice(i, i + 2), 16) / 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; }); return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!; };
export const contrast = (a: string, b: string) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
/** The accent as text on white: darkened until it reads at WCAG AA (4.5:1). */
/** The accent lightened until it reads on the dark looks (≥5.2:1 on #0a0a0f). */
export function readableOnDark(c: string) { let k = 0, x = c; while (contrast(x, "#0a0a0f") < 5.2 && k < 0.95) { k += 0.05; x = tint(c, 1 - k, "#ffffff"); } return x; }
export function readableOnWhite(c: string) { let k = 1, x = c; while (contrast(x, "#ffffff") < 5.2 && k > 0.2) { k -= 0.05; x = tint(c, k, "#000000"); } return x; }
/** Text on an accent background: white when it reads at AA, else near-black. */
export const onColor = (c: string) => (contrast("#ffffff", c) >= 4.5 ? "#ffffff" : "#12121a");
export const brandAccent = (b: Brand) => hex(b.colors.find((c) => /^#[0-9a-f]{6}$/i.test(c) && !/^#(f|e)/i.test(c)), "#3b45e0");
export const accentOf = (b: Brand, v?: RenderVersion | null) => hex(v?.accent, brandAccent(b));
export const initials = (n: string) => stripHL(n).replace(/[^\p{L}\p{N} ]/gu, "").split(/\s+/).filter(Boolean).map((x) => x[0]).join("").slice(0, 2).toUpperCase() || "•";
/** A stable dark color for a company mark. */
export function inkOf(name: string) { let h = 0; for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0; return ["#1e3a8a", "#004c8f", "#0b3d91", "#97144d", "#111111", "#14532d", "#7c2d12", "#3730a3"][h % 8]!; }
export const fieldName = (label: string) => label.replace(/\(.*\)/, "").trim().toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "").slice(0, 40) || "field";
