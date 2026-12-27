// Landing page renderer (lib/lp-render.ts): the brand logo and mark, the visiting company's mark, and the CSS that shows
// the dark-background logo where the page is dark.
import { stripHL } from "../abm-lp-tags";
import { esc, httpsUrl, initials, inkOf } from "./helpers";
import type { Brand, Ctx } from "./types";

const NEUTRAL_MARK = `<svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor" aria-hidden="true"><rect x="3" y="3" width="8" height="8" rx="2"/><rect x="13" y="3" width="8" height="8" rx="2" opacity=".6"/><rect x="3" y="13" width="8" height="8" rx="2" opacity=".6"/><rect x="13" y="13" width="8" height="8" rx="2"/></svg>`;
/** The brand logo as <img>: with a dark-background version, both, and the page's CSS shows the one that fits the
 *  background it sits on (.lgl on light, .lgd on dark; see DARK_BG). */
export function logoImgs(brand: Brand, alt = ""): string {
  const l = httpsUrl(brand.logoUrl); if (!l) return "";
  const d = httpsUrl(brand.logoDarkUrl);
  const img = (u: string, cls = "") => `<img${cls ? ` class="${cls}"` : ""} src="${esc(u)}" alt="${esc(alt)}" referrerpolicy="no-referrer">`;
  return d && d !== l ? `${img(l, "lgl")}${img(d, "lgd")}` : img(l);
}
/** Where a page is dark behind the logo: dark footers, dark heroes and the top bar over them, dark bands, the video
 *  stand-in, the dark look, dark palettes (.lpdk) and a dark solid top (.lpdkt). */
const DARK_BG = [".lp .ftr:not(.fsimple)", ".lp .vgen", ".lp .hdark", ".lp .hbook", ".lp .bg-dark", ".lp .nav:has(+ main>.hero.hdark:first-child)", ".lp .nav:has(+ main>.hero.hbook:first-child)", ".lp.k-dark", ".lp.lpdk", ".lp.lpdkt .nav", ".lp.lpdkt .hero:not(.hdark):not(.hbook)"];
export const LOGO_CSS = `.lp .lgd{display:none!important}${DARK_BG.map((x) => `${x} .lgl`).join(",")}{display:none!important}${DARK_BG.map((x) => `${x} .lgd`).join(",")}{display:inline-block!important}`;
export function brandMark(c: Ctx) {
  const logo = httpsUrl(c.brand.logoUrl);
  // No logo and no name yet (brand not set up): a neutral mark, never a lone dot.
  if (!logo && !stripHL(c.brand.name ?? "").trim()) return `<span class="brand" aria-label="Home"><span class="bmark">${NEUTRAL_MARK}</span></span>`;
  return logo ? `<span class="brand">${logoImgs(c.brand, c.brand.name)}</span>` : `<span class="brand"><span class="bmark">${esc(initials(c.brand.name || "•").slice(0, 1))}</span>${esc(c.brand.name)}</span>`;
}
export function companyMark(c: Ctx, small = false) {
  const a = c.o.account!; const logo = httpsUrl(a.logo);
  return logo && !small ? `<img src="${esc(logo)}" alt="" referrerpolicy="no-referrer">` : `<i class="cmk" style="background:${inkOf(a.name)}">${esc(initials(a.name))}</i>`;
}
