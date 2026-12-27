// Company logos on the landing page builder screens. Pure, so the rule is tested. Logos come from the site-icon
// service; for a domain it doesn't know it answers with a generic globe at 16 px, even when asked for 64. So: ask for
// 64 px and treat a 16 px (or smaller) answer as "no logo"; show initials on a stable color instead. Made-up demo
// domains never ask the service at all.

export const DEMO_A = "glow|salt|vela|copper|pebble|tide|meadow|fern|ridge|halo|lumen|juniper|clover|ember|willow|nova";
export const DEMO_B = "skin|botanicals|beauty|labs|andco|goods|studio|naturals|house|apothecary|systems|group|partners|software|logistics|health|capital|works";
const DEMO_RE = new RegExp(`^(${DEMO_A})(${DEMO_B})\\.(com|io|co|example)$`);
const DEMO_EXTRA = new Set(["granitefreight.com", "orchiddental.com", "bluefinadvisory.com", "fernway.io"]);
/** The demo's made-up companies (no real site icon; never ask the icon service). */
export const isDemoDomain = (d: string) => { const x = d.replace(/^www\./, "").toLowerCase(); return DEMO_RE.test(x) || DEMO_EXTRA.has(x) || x.endsWith(".example"); };

const FAV = /^https:\/\/(www\.)?google\.com\/s2\/favicons\?/;
/** A domain's icon, fetched and kept by the app's own server (/api/icon): the screens never ask Google's favicon service
 *  which companies are being looked at. A site without one answers 404 (initials). `size` is kept for callers. */
export const faviconUrl = (domain: string, _size = 64) => `/api/icon?d=${encodeURIComponent(domain)}`;
export const isFaviconService = (src?: string) => !!src && FAV.test(src);
const domainOf = (s?: string) => String(s ?? "").trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").split(/[/?#]/)[0] ?? "";

/** The link to load for a company's logo: their own logo link as given, the app's icon link for a domain (an old Google
 *  favicon link becomes one too), or ""
 *  (initials) when there's nothing worth asking for. `skipDomain` says a domain is made up (demo data). */
export function logoSrc(o: { src?: string; domain?: string }, skipDomain?: (d: string) => boolean): string {
  const src = String(o.src ?? "").trim();
  if (src && /^https:\/\//.test(src) && !isFaviconService(src)) return src;
  let d = domainOf(o.domain);
  if (!d && isFaviconService(src)) { try { d = domainOf(new URL(src).searchParams.get("domain") ?? ""); } catch { d = ""; } }
  if (!d || !/^[a-z0-9.-]+\.[a-z]{2,}$/.test(d) || skipDomain?.(d)) return "";
  return faviconUrl(d);
}
/** After the picture loaded: is it the icon service's globe (no real logo)? */
export const isPlaceholderIcon = (src: string, naturalWidth: number) => isFaviconService(src) && naturalWidth > 0 && naturalWidth <= 16;

const INKS = ["#1e3a8a", "#004c8f", "#0b3d91", "#97144d", "#111111", "#14532d", "#7c2d12", "#3730a3"];
/** A stable color per name for the initials tile. */
export const inkOf = (n: string) => { let h = 0; for (const c of n) h = (h * 31 + c.charCodeAt(0)) >>> 0; return INKS[h % INKS.length]!; };
/** "Fifth Third Bank" → "FT"; "notion" → "NO". */
export const initialsOf = (n: string) => {
  const w = String(n ?? "").replace(/[^\p{L}\p{N} ]/gu, "").split(/\s+/).filter(Boolean);
  if (!w.length) return "•";
  return (w.length > 1 ? w[0]![0]! + w[1]![0]! : w[0]!.slice(0, 2)).toUpperCase();
};
