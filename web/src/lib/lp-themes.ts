// Design palettes: each full-page design (lib/lp-designs.ts) carries its own palette and type on the hero's `theme`
// field (navy + lime, cream + serif, black + orange, a solid purple top…). The hero's `colors` field set to "brand"
// keeps the design's neutrals, type and shape but takes the customer's brand color. A page with no `theme` uses the
// plain look. Pure strings; lib/lp-render.ts calls these. Fonts are Google Fonts with weights 400–800 (the renderer
// asks for those).

export type Theme = {
  key: string; name: string;
  /** Buttons, highlights, numbers. */
  accent: string;
  /** Dark pages need the design's look to be "dark" (its dark rules); light pages work with any light look. */
  mode: "light" | "dark";
  /** Page neutrals. Dark pages: bg + band only. */
  bg: string; soft?: string; card?: string; line?: string; ink?: string; muted?: string;
  /** Dark bands, dark heroes (report cover, dark gradient), the footer. */
  band: string;
  /** The top of the page: a glow of the accent, plain page color, a grid, or a solid color block. */
  hero: "glow" | "plain" | "grid" | "solid";
  /** Solid tops: the block color, its text, its button and its highlight (own colors; brand mode derives them). */
  heroColor?: string; heroInk?: string; heroAc?: string; heroHl?: string;
  head: string; body: string; weight?: number; italic?: boolean; radius?: number; big?: boolean;
};

const L = (t: Omit<Theme, "mode">): Theme => ({ mode: "light", ...t });
const D = (t: Omit<Theme, "mode">): Theme => ({ mode: "dark", ...t });

export const THEMES: Theme[] = [
  // ---- dark ----
  D({ key: "night", name: "Navy + lime", accent: "#c6f432", bg: "#0a1630", band: "#0f1f42", hero: "glow", head: "Inter Tight", body: "Inter", weight: 800, radius: 8 }),
  D({ key: "ember", name: "Black + orange", accent: "#ff6b2c", bg: "#0c0b0a", band: "#181412", hero: "glow", head: "Archivo", body: "Inter", weight: 800, radius: 999 }),
  D({ key: "graphite", name: "Graphite", accent: "#7cc4ff", bg: "#1b1c20", band: "#24262c", hero: "grid", head: "Manrope", body: "Manrope", weight: 800, radius: 10 }),
  D({ key: "forest", name: "Forest + serif", accent: "#efdfae", bg: "#0f2a1f", band: "#14362a", hero: "glow", head: "Fraunces", body: "Inter", weight: 600, italic: true, radius: 4 }),
  D({ key: "harbor", name: "Deep teal", accent: "#4fe0c2", bg: "#07282a", band: "#0c3538", hero: "glow", head: "Plus Jakarta Sans", body: "Plus Jakarta Sans", weight: 800, radius: 12 }),
  D({ key: "plum", name: "Plum + pink", accent: "#ff7ab8", bg: "#1a0f2e", band: "#251640", hero: "glow", head: "Sora", body: "Inter", weight: 700, radius: 999 }),
  D({ key: "gold", name: "Black + gold", accent: "#e3b34c", bg: "#0b0b0d", band: "#161618", hero: "glow", head: "Playfair Display", body: "Inter", weight: 700, italic: true, radius: 2 }),
  D({ key: "abyss", name: "Ocean", accent: "#38bdf8", bg: "#061826", band: "#0b2236", hero: "glow", head: "Lexend", body: "Inter", weight: 700, radius: 10 }),
  // ---- light ----
  L({ key: "linen", name: "Cream + serif", accent: "#1f1a16", bg: "#f5efe4", soft: "#ece3d3", card: "#fbf8f2", line: "#e2d7c4", ink: "#2a2119", muted: "#6b5d4f", band: "#2a2119", hero: "plain", head: "Playfair Display", body: "Inter", weight: 600, italic: true, radius: 4 }),
  L({ key: "sand", name: "Sand + brown", accent: "#7a4a26", bg: "#efe3cf", soft: "#e6d6bd", card: "#f8f1e5", line: "#dccaae", ink: "#3b2a1a", muted: "#6e5844", band: "#3b2a1a", hero: "plain", head: "Newsreader", body: "Inter", weight: 600, italic: true, radius: 999 }),
  L({ key: "meadow", name: "White + green", accent: "#15803d", bg: "#ffffff", soft: "#f0f7f1", line: "#e1ece4", ink: "#0f1f15", muted: "#4b5b50", band: "#0f2a1a", hero: "glow", head: "Plus Jakarta Sans", body: "Inter", weight: 800, radius: 10 }),
  L({ key: "blush", name: "Blush", accent: "#e0245e", bg: "#fdf1f2", soft: "#fbe4e8", card: "#ffffff", line: "#f3d3da", ink: "#3a1520", muted: "#7a5560", band: "#3a1520", hero: "plain", head: "Outfit", body: "Outfit", weight: 700, radius: 999 }),
  L({ key: "mint", name: "Mint", accent: "#0f766e", bg: "#effaf6", soft: "#ddf3eb", card: "#ffffff", line: "#cdeadf", ink: "#0d2b25", muted: "#4a6660", band: "#0d2b25", hero: "glow", head: "Figtree", body: "Figtree", weight: 800, radius: 12 }),
  L({ key: "press", name: "Editorial serif", accent: "#d92d20", bg: "#fbfaf7", soft: "#f2efe7", card: "#ffffff", line: "#e2ddd1", ink: "#111111", muted: "#4a4a4a", band: "#111111", hero: "plain", head: "Source Serif 4", body: "Inter", weight: 700, radius: 2 }),
  L({ key: "glacier", name: "Pale blue", accent: "#2457d6", bg: "#eef4ff", soft: "#e1ebff", card: "#ffffff", line: "#d3e0fa", ink: "#0d1b3a", muted: "#4a5878", band: "#0d1b3a", hero: "glow", head: "Manrope", body: "Manrope", weight: 800, radius: 10 }),
  L({ key: "lilac", name: "Lilac", accent: "#7c3aed", bg: "#f8f5ff", soft: "#efe9ff", card: "#ffffff", line: "#e4dcfb", ink: "#1d1238", muted: "#5b5275", band: "#1d1238", hero: "glow", head: "Urbanist", body: "Urbanist", weight: 800, radius: 999 }),
  L({ key: "tangerine", name: "White + orange", accent: "#ea580c", bg: "#ffffff", soft: "#fff4ec", line: "#f5e1d3", ink: "#1c1410", muted: "#5e5049", band: "#1c1410", hero: "glow", head: "Sora", body: "Inter", weight: 700, radius: 10 }),
  L({ key: "sage", name: "Sage + serif", accent: "#4d6b2f", bg: "#f1f3ea", soft: "#e5e9da", card: "#fafbf6", line: "#d9dfc8", ink: "#1f2a14", muted: "#59634b", band: "#1f2a14", hero: "plain", head: "Fraunces", body: "Inter", weight: 600, italic: true, radius: 999 }),
  L({ key: "peach", name: "Peach + rust", accent: "#c2410c", bg: "#fff3ea", soft: "#ffe6d5", card: "#ffffff", line: "#f6d6c0", ink: "#3a1a0c", muted: "#6f4f40", band: "#3a1a0c", hero: "plain", head: "Epilogue", body: "Inter", weight: 800, radius: 8 }),
  L({ key: "mono", name: "Black + white", accent: "#111111", bg: "#ffffff", soft: "#f4f4f4", line: "#e4e4e4", ink: "#111111", muted: "#555555", band: "#111111", hero: "plain", head: "Schibsted Grotesk", body: "Inter", weight: 800, radius: 0, big: true }),
  L({ key: "stone", name: "Warm gray + amber", accent: "#b45309", bg: "#f6f5f3", soft: "#ecebe7", card: "#ffffff", line: "#e0ded8", ink: "#1c1917", muted: "#57534e", band: "#1c1917", hero: "grid", head: "Inter", body: "Inter", weight: 700, radius: 6 }),
  L({ key: "aqua", name: "Aqua", accent: "#0e7490", bg: "#ecfbfd", soft: "#d9f4f8", card: "#ffffff", line: "#c8eaf0", ink: "#0b2a33", muted: "#4a6a73", band: "#0b2a33", hero: "glow", head: "Lexend", body: "Inter", weight: 700, radius: 12 }),
  L({ key: "butter", name: "Butter + green", accent: "#166534", bg: "#fffbea", soft: "#fdf3c4", card: "#ffffff", line: "#f0e5b0", ink: "#1d2410", muted: "#5d5a3e", band: "#1d2410", hero: "plain", head: "Bricolage Grotesque", body: "Inter", weight: 800, radius: 999 }),
  // ---- light page, solid color top ----
  L({ key: "violet", name: "Solid purple", accent: "#6d28d9", bg: "#ffffff", soft: "#f5f3ff", line: "#e9e3fb", band: "#2e1065", hero: "solid", heroColor: "#5b21b6", heroInk: "#ffffff", heroAc: "#facc15", heroHl: "#fde047", head: "Bricolage Grotesque", body: "Inter", weight: 800, radius: 10 }),
  L({ key: "taxi", name: "Yellow + black", accent: "#111111", bg: "#ffffff", soft: "#fffbe0", line: "#efe8c4", band: "#111111", hero: "solid", heroColor: "#ffd400", heroInk: "#111111", heroAc: "#111111", heroHl: "#111111", head: "Archivo", body: "Inter", weight: 800, radius: 6, big: true }),
  L({ key: "signal", name: "Red", accent: "#d7261e", bg: "#ffffff", soft: "#fff1ef", line: "#f6dcd8", band: "#1f0a08", hero: "solid", heroColor: "#d7261e", heroInk: "#ffffff", heroAc: "#ffffff", heroHl: "#ffd9d2", head: "Inter Tight", body: "Inter", weight: 800, radius: 8 }),
  L({ key: "teal", name: "Teal", accent: "#0f766e", bg: "#ffffff", soft: "#ecf8f6", line: "#d4ece8", band: "#062e2a", hero: "solid", heroColor: "#0f6e66", heroInk: "#ffffff", heroAc: "#fde68a", heroHl: "#fde68a", head: "DM Sans", body: "DM Sans", weight: 700, radius: 999 }),
  L({ key: "coral", name: "Coral", accent: "#d9472f", bg: "#ffffff", soft: "#fff1ec", line: "#f7dcd3", band: "#2a1410", hero: "solid", heroColor: "#ff7a5c", heroInk: "#1f1f1f", heroAc: "#1f1f1f", heroHl: "#1f1f1f", head: "Poppins", body: "Inter", weight: 700, radius: 999 }),
  L({ key: "cobalt", name: "Cobalt", accent: "#1d4ed8", bg: "#ffffff", soft: "#eef3ff", line: "#dbe4fb", band: "#0b1b4d", hero: "solid", heroColor: "#1e3fae", heroInk: "#ffffff", heroAc: "#ffffff", heroHl: "#a5c8ff", head: "Plus Jakarta Sans", body: "Inter", weight: 800, radius: 8 }),
  L({ key: "berry", name: "Berry", accent: "#be185d", bg: "#ffffff", soft: "#fdf0f6", line: "#f6dbe7", band: "#3b0a20", hero: "solid", heroColor: "#9d174d", heroInk: "#ffffff", heroAc: "#ffffff", heroHl: "#fbcfe8", head: "Outfit", body: "Inter", weight: 800, radius: 999 }),
];
export const themeOf = (v: string | undefined): Theme | undefined => { const k = String(v ?? "").trim().toLowerCase(); return k ? THEMES.find((t) => t.key === k) : undefined; };
/** "brand" on the hero's `colors` field: the design's look with the customer's brand color. */
export const brandColors = (v: string | undefined) => String(v ?? "").trim().toLowerCase() === "brand";
/** The two dots a gallery card shows for a theme. */
export const swatchOf = (t: Theme): [string, string] => [t.hero === "solid" ? t.heroColor! : t.mode === "dark" ? t.bg : t.bg === "#ffffff" ? t.ink ?? "#111" : t.bg, t.hero === "solid" ? t.heroAc! : t.accent];

type Fx = { tint: (c: string, k: number, to?: string) => string; onColor: (c: string) => string; readableOnWhite: (c: string) => string; contrast: (a: string, b: string) => number };

/** The theme's CSS, scoped to `.lp.t-<key>`; emitted after the look's rules so it wins. `accent` is the page's accent
 *  (the theme's, or the brand's in brand mode). */
export function themeCss(th: Theme, accent: string, brand: boolean, fx: Fx): string {
  const P = `.lp.t-${th.key}`; const { tint } = fx;
  const out: string[] = [];
  const R = th.radius ?? 10; const W = th.weight ?? 800;
  const notDark = `.hero:not(.hdark):not(.hbook)`;
  // Type and shape.
  out.push(`${P} h1,${P} h2{font-weight:${W}}${P} h1{letter-spacing:${th.italic ? "-.02em" : "-.035em"}}${P} .cta1,${P} .cta2,${P} .navcta,${P} .form button,${P} .hform button{border-radius:${R}px}`);
  if (th.italic) out.push(`${P} h1 .hl,${P} h2 em{font-style:italic;font-weight:${Math.max(400, W - 200)}}`);
  // Numbers on the accent band read in the accent's own text color (the dark look would paint them in the accent).
  out.push(`${P} .nacc .ngrid b,${P} .nacc .ngrid span,${P} .nacc h2{color:var(--on)}`);
  if (th.big) out.push(`${P} ${notDark}:not(.hctr) h1{font-size:58px;line-height:1.02}${P} .hctr h1{font-size:70px;line-height:1}`);
  if (th.mode === "dark") {
    const bg = th.bg, band = th.band;
    out.push(`${P}{background:${bg}}${P} .nav,${P} .fsimple{background:${bg}}${P} .nband,${P} .csplit,${P} .ftr:not(.fsimple),${P} .soft,${P} .bg-soft{background:${band}}`,
      `${P} ${notDark} .heroBg{background:${th.hero === "grid" ? `linear-gradient(180deg,transparent,${bg} 92%),linear-gradient(rgb(255 255 255/.05) 1px,transparent 1px) 0 0/44px 44px,linear-gradient(90deg,rgb(255 255 255/.05) 1px,transparent 1px) 0 0/44px 44px,${bg}` : `radial-gradient(60% 70% at 80% 0%,${accent}2e,transparent 70%),radial-gradient(45% 55% at 0% 100%,${accent}1a,transparent 70%),${bg}`}}`,
      `${P} .hdark,${P} .hdark .heroBg,${P} .hbook{background:${bg}}${P} .hbook .heroBg{background:radial-gradient(60% 80% at 85% 20%,${accent}33,transparent 70%),${bg}}`,
      `${P} .sline .dot{box-shadow:0 0 0 8px ${bg},0 0 0 9px rgb(255 255 255/.15)}${P} .tl li:before{background:${bg}}`);
    return out.join("\n");
  }
  const bg = th.bg, soft = th.soft ?? tint(accent, .06), card = th.card ?? "#ffffff", line = th.line ?? tint(accent, .14), ink = th.ink ?? "#12121a", muted = th.muted ?? "#55556a", band = th.band;
  out.push(`${P}{background:${bg};color:${ink}}${P} .nav,${P} .fsimple{background:${bg};border-color:${line}}${P} .soft,${P} .bg-soft{background:${soft}}`,
    `${P} .card,${P} .bt,${P} .qc,${P} .mc,${P} .pc,${P} .ib,${P} .vc,${P} .spk,${P} .casep,${P} .qcard{background:${card};border-color:${line}}${P} details,${P} td,${P} th,${P} .logos,${P} .ngrid>div,${P} .hctr .eyebrow{border-color:${line}}`,
    `${P} ${notDark} .heroSub,${P} .secSub,${P} .card p,${P} .bt p,${P} .ib p,${P} .vc p,${P} details p,${P} .muted,${P} .arow p,${P} .sline p,${P} .tl p,${P} .mc p,${P} .spk span,${P} ${notDark} .prep{color:${muted}}`,
    `${P} .nband,${P} .csplit,${P} .ftr:not(.fsimple),${P} .hdark,${P} .hdark .heroBg,${P} .hbook{background:${band}}${P} .hbook .heroBg{background:radial-gradient(60% 80% at 85% 20%,${tint(accent, .5, band)},transparent 70%),${band}}${P} .navcta{background:${accent};color:${fx.onColor(accent)}!important}`);
  if (th.hero === "solid") {
    // A solid color top (nav + hero) with its own text, button and highlight. Brand mode: the brand color is the block.
    const hc = brand ? accent : th.heroColor!; const hink = brand ? fx.onColor(hc) : th.heroInk!;
    const light = hink !== "#12121a" && fx.contrast(hink, "#ffffff") < 1.5;
    const hac = brand ? (light ? "#ffffff" : "#12121a") : th.heroAc!; const hon = brand && light ? fx.readableOnWhite(hc) : fx.onColor(hac);
    const hhl = brand ? hink : th.heroHl!;
    out.push(`${P} ${notDark}{background:${hc};color:${hink};--ac:${hac};--on:${hon};--act:${hhl};--acs:${light ? "rgb(255 255 255/.16)" : "rgb(0 0 0/.08)"}}${P} ${notDark} .heroBg{background:radial-gradient(55% 80% at 90% 0%,rgb(255 255 255/${light ? ".14" : ".28"}),transparent 70%),${hc}}`,
      `${P} ${notDark} h1,${P} ${notDark} .eyebrow{color:${hink}}${P} ${notDark} h1 .hl{color:${hhl}}${P} ${notDark} .heroSub,${P} ${notDark} .prep,${P} ${notDark} .tk li{color:${hink};opacity:.86}${P} ${notDark} .cta2{background:transparent;border-color:${light ? "rgb(255 255 255/.4)" : "rgb(0 0 0/.3)"};color:${hink}}`,
      `${P} ${notDark} .hctr .eyebrow,${P} .hctr .eyebrow{background:${light ? "rgb(255 255 255/.12)" : "rgb(0 0 0/.06)"};border-color:${light ? "rgb(255 255 255/.25)" : "rgb(0 0 0/.15)"};box-shadow:none}${P} ${notDark} .hstats{background:${light ? "rgb(255 255 255/.1)" : "rgb(255 255 255/.5)"};border-color:${light ? "rgb(255 255 255/.2)" : "rgb(0 0 0/.12)"}}${P} ${notDark} .hstats>div{border-color:${light ? "rgb(255 255 255/.2)" : "rgb(0 0 0/.12)"}}${P} ${notDark} .hstats b{color:${hhl}}${P} ${notDark} .hstats span{color:${hink};opacity:.8}`,
      `${P} ${notDark} .hwall .wm{background:${light ? "rgb(255 255 255/.1)" : "rgb(255 255 255/.45)"};border-color:${light ? "rgb(255 255 255/.18)" : "rgb(0 0 0/.1)"};color:${hink}}${P} ${notDark} .wm{color:${hink};opacity:.85}${P} ${notDark} .tk li:before{background:${light ? "rgb(255 255 255/.18)" : "rgb(0 0 0/.1)"};color:${hink}}`,
      `${P} .nav{background:${hc};border-color:transparent;color:${hink}}${P} .nav .navcta{background:${hac};color:${hon}!important}${P} .nav .pills{background:${light ? "rgb(255 255 255/.14)" : "rgb(0 0 0/.07)"}}${P} .nav .pills a{color:${hink}}${P} .nav .bmark{box-shadow:0 0 0 2px ${light ? "rgb(255 255 255/.5)" : "transparent"}}${P} .nav .brand{color:${hink}}`);
  } else {
    const hero = th.hero === "plain" ? bg : th.hero === "grid"
      ? `linear-gradient(180deg,transparent,${bg} 92%),linear-gradient(${line} 1px,transparent 1px) 0 0/44px 44px,linear-gradient(90deg,${line} 1px,transparent 1px) 0 0/44px 44px,${bg}`
      : `radial-gradient(55% 70% at 88% 8%,${tint(accent, .16, bg)},transparent 70%),radial-gradient(40% 50% at 5% 95%,${tint(accent, .08, bg)},transparent 70%),${bg}`;
    out.push(`${P} ${notDark} .heroBg{background:${hero}}`);
  }
  return out.join("\n");
}
/** On phones the big-type headline comes back to the phone size. */
export const themePhoneCss = (th: Theme) => (th.big ? `.lp.t-${th.key} .hero h1{font-size:34px;line-height:1.05}` : "");
