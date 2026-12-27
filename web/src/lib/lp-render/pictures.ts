// Landing page renderer (lib/lp-render.ts): drawn pictures: hero illustrations, wordmarks, product shots, small feature
// mocks, faces, icons and the ebook cover; plus the logo and number lists blocks borrow from the page.
import type { Section } from "../lp";
import { stripHL } from "../abm-lp-tags";
import { mockHtml, mockKind, photoImg, pic, portraitOf, type MockData } from "../lp-looks";
import { esc, httpsUrl, initials, lines } from "./helpers";
import { E, items, W } from "./text";
import type { Ctx } from "./types";

export const ILLO: Record<string, (a: string, b: string) => string> = {
  factory: (a, b) => `<svg class="illo" viewBox="0 0 600 320" preserveAspectRatio="xMaxYMax meet" aria-hidden="true"><g fill="${a}"><rect x="40" y="170" width="120" height="150"/><path d="M160 320V190l60-35v35l60-35v35l60-35v165Z"/><rect x="360" y="120" width="34" height="200"/><rect x="410" y="90" width="28" height="230"/><rect x="455" y="180" width="140" height="140"/></g><g fill="${b}"><circle cx="377" cy="95" r="16"/><circle cx="392" cy="70" r="12"/><circle cx="424" cy="62" r="13"/><circle cx="436" cy="40" r="9"/></g><g fill="#fff" opacity=".7"><rect x="60" y="200" width="22" height="22"/><rect x="100" y="200" width="22" height="22"/><rect x="475" y="205" width="24" height="18"/><rect x="515" y="205" width="24" height="18"/><rect x="555" y="205" width="24" height="18"/></g></svg>`,
  bank: (a, b) => `<svg class="illo" viewBox="0 0 600 320" preserveAspectRatio="xMaxYMax meet" aria-hidden="true"><g fill="${a}"><path d="M300 60 470 130H130Z"/><rect x="140" y="140" width="320" height="16"/><rect x="160" y="160" width="26" height="120"/><rect x="220" y="160" width="26" height="120"/><rect x="280" y="160" width="26" height="120"/><rect x="340" y="160" width="26" height="120"/><rect x="400" y="160" width="26" height="120"/><rect x="130" y="280" width="340" height="20"/><rect x="500" y="110" width="80" height="210"/></g><g fill="${b}"><rect x="512" y="125" width="16" height="16"/><rect x="540" y="125" width="16" height="16"/><rect x="512" y="155" width="16" height="16"/><rect x="540" y="155" width="16" height="16"/></g></svg>`,
  office: (a, b) => `<svg class="illo" viewBox="0 0 600 320" preserveAspectRatio="xMaxYMax meet" aria-hidden="true"><g fill="${a}"><rect x="120" y="90" width="110" height="230"/><rect x="250" y="40" width="130" height="280"/><rect x="400" y="130" width="90" height="190"/><rect x="505" y="170" width="80" height="150"/></g><g fill="${b}">${[0, 1, 2, 3, 4, 5].map((r) => [0, 1, 2].map((c) => `<rect x="${268 + c * 38}" y="${62 + r * 40}" width="20" height="22"/>`).join("")).join("")}${[0, 1, 2, 3].map((r) => `<rect x="140" y="${110 + r * 48}" width="70" height="20"/>`).join("")}</g></svg>`,
};
export const avatarOf = (who: string) => initials(who.split(/[·,|]/)[0] ?? who);
/** A wordmark: a logo link as an image, else the name with a small mark. */
/** A made-up wordmark for a name with no logo: one of eight glyphs and a type style picked from the name, so a row of
 *  sample logos reads like real brands, not gray boxes. */
const GLYPHS = [
  `<circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="3.2"/>`, `<path d="M12 3l9 17H3z"/>`, `<rect x="3" y="3" width="7" height="18" rx="2"/><rect x="14" y="8" width="7" height="13" rx="2"/>`,
  `<path d="M12 2l10 10-10 10L2 12z"/>`, `<path d="M12 2v20M2 12h20M5 5l14 14M19 5L5 19" stroke="currentColor" stroke-width="3" stroke-linecap="round"/>`, `<path d="M3 21a9 9 0 0118 0z"/><circle cx="12" cy="6" r="4"/>`,
  `<rect x="2" y="2" width="20" height="20" rx="6"/><circle cx="12" cy="12" r="4.5" fill="#fff"/>`, `<path d="M4 20L12 4l8 16h-5l-3-6-3 6z"/>`];
export function wordmark(n: string, c: Ctx) {
  const t = stripHL(n); let h = 0; for (const ch of t) h = (h * 33 + ch.charCodeAt(0)) >>> 0;
  const st = ["font-weight:800;letter-spacing:-.03em", "font-weight:700;letter-spacing:.03em;text-transform:uppercase;font-size:.8em", "font-weight:700;letter-spacing:-.02em", "font-weight:600;letter-spacing:-.01em"][h % 4]!;
  return `<svg class="gl" viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="currentColor">${GLYPHS[(h >>> 3) % GLYPHS.length]}</svg><span style="${st}">${E(n, c)}</span>`;
}
export function wmark(n: string, c: Ctx, cls = "wm") { const u = httpsUrl(n); return u ? `<span class="${cls}"><img src="${esc(u)}" alt="" width="112" height="28" referrerpolicy="no-referrer"></span>` : `<span class="${cls} wm2">${wordmark(n, c)}</span>`; }
export const STARS = `<span class="stars" aria-label="5 out of 5">★★★★★</span>`;
/** The product, drawn: browser frame, sidebar, KPI tiles with deltas, an area chart and rows with avatars and status
 *  pills, from the hero's own shot fields (title, numbers, rows). Pure HTML/CSS/SVG; no pictures to load. */
export function appShot(s: Section, c: Ctx, dark = false): string {
  const k = mockKind(W(s, "mock", c));
  if (!k || k === "dashboard") return dashShot(s, c, dark);
  const a = c.o.account;
  const d: MockData = { title: E(W(s, "shot_title", c) || (a ? `${a.name} · overview` : "Overview"), c), brand: esc(c.brand.name || ""), host: `app.${esc((c.brand.name || "yourapp").toLowerCase().replace(/[^a-z0-9]+/g, "")) || "yourapp"}.com`,
    kpis: items(s, "kpis", c).slice(0, 3).map((r) => [E(r[0] ?? "", c), E(r[1] ?? "", c)]), rows: items(s, "rows", c).slice(0, 6).map((r) => [E(r[0] ?? "", c), E(r[1] ?? "", c), E(r[2] ?? "", c), stripHL(r[3] ?? "")]), account: a ? esc(a.name) : undefined };
  return mockHtml(k, d, dark);
}
/** A person's face for a quote: their own photo (a picture cell), else the sample portrait for a sample name, else "". */
export function face(who: string, own: string | undefined, size: number, cls = "av", alt = "") {
  const src = pic(own) || portraitOf(stripHL(who));
  return src ? photoImg(src, { w: size, h: size, cls, alt, sizes: `${size}px` }) : "";
}
export const subList = (pts: string | undefined, c: Ctx) => { const ps = String(pts ?? "").split(";").map((x) => x.trim()).filter(Boolean); return ps.length ? `<ul class="ibl">${ps.map((x) => `<li>${E(x, c)}</li>`).join("")}</ul>` : ""; };
/** Small pictures for feature cards past the first three: toggles, people and a trend. */
export function mini(i: number, title: string, c: Ctx): string {
  const v = i % 6;
  if (v < 3) return mock(v, title, c);
  const t = E(title, c);
  if (v === 3) return `<div class="mck"><div class="mkh"><b>${t}</b><span>Settings</span></div>${[["Alert owners before due dates", 1], ["Weekly digest to the team", 1], ["Flag items at risk", 1], ["Auto-assign new items", 0]].map(([l, on]) => `<p class="mvt"><span class="mkt">${l}</span><i${on ? ' class="on"' : ""}></i></p>`).join("")}</div>`;
  if (v === 4) return `<div class="mck"><div class="mkh"><b>${t}</b><span>Team</span></div><div class="mva">${["#6366f1", "#0ea5e9", "#f59e0b", "#10b981", "#ec4899"].map((col, j) => `<i style="background:${col}">${"SMLJD"[j]}</i>`).join("")}<span>+12</span></div><p class="mvb"><b>Sarah</b> assigned <b>Q4 plan</b> to <b>Marcus</b> · 2m</p></div>`;
  return `<div class="mck"><div class="mkh"><b>${t}</b><span>Last 90 days</span></div><div class="mvs"><b>9.4 hrs</b><em>▲ 31%</em></div><svg class="mvl" viewBox="0 0 200 50" preserveAspectRatio="none"><polyline points="0,44 25,40 50,42 75,30 100,33 125,22 150,24 175,12 200,8"/></svg></div>`;
}
function dashShot(s: Section, c: Ctx, dark = false): string {
  const kp = items(s, "kpis", c).slice(0, 3); const rw = items(s, "rows", c).slice(0, 4); const a = c.o.account;
  const title = W(s, "shot_title", c) || (a ? `${a.name} · overview` : "Overview");
  const tone = (fl: string, t?: string) => (/^(ok|warn|risk|info)$/.test(t ?? "") ? t! : /risk|missing|late|overdue/i.test(fl) ? "risk" : /done|ok|signed|saved|paid|live|approved/i.test(fl) ? "ok" : "warn");
  const delta = ["+12%", "+4", "+2.1%"];
  const nav = ["Overview", "Pipeline", "Accounts", "Reports", "Settings"];
  const line = [64, 58, 70, 52, 60, 38, 44, 26, 30, 18];
  const pts = line.map((y, i) => `${(i * 400) / (line.length - 1)},${y}`).join(" ");
  return `<div class="app${dark ? " dk" : ""}" aria-hidden="true"><div class="abar"><span class="dot3"><i></i><i></i><i></i></span><span class="url">app.${esc((c.brand.name || "yourapp").toLowerCase().replace(/[^a-z0-9]+/g, ""))}.com</span></div>
<div class="abody"><div class="aside"><span class="am">${esc(initials(c.brand.name || "•").slice(0, 1))}</span>${nav.map((x, i) => `<span class="an${i === 0 ? " on" : ""}"><i></i>${x}</span>`).join("")}</div>
<div class="amain"><div class="ahd"><b>${E(title, c)}</b><span class="avs">${["#f59e0b", "#10b981", "#6366f1"].map((col, i) => `<i style="background:${col}">${"JMS"[i]}</i>`).join("")}</span></div>
${kp.length ? `<div class="akpi">${kp.map(([v, l], i) => `<div><span>${E(l ?? "", c)}</span><b>${E(v ?? "", c)}</b><em>${delta[i]}</em></div>`).join("")}</div>` : ""}
<div class="achart"><svg viewBox="0 0 400 80" preserveAspectRatio="none"><defs><linearGradient id="ag${esc(s.id)}" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="var(--ac)" stop-opacity=".35"/><stop offset="1" stop-color="var(--ac)" stop-opacity="0"/></linearGradient></defs><g stroke="currentColor" stroke-opacity=".08">${[20, 40, 60].map((y) => `<line x1="0" x2="400" y1="${y}" y2="${y}"/>`).join("")}</g><polygon points="0,80 ${pts} 400,80" fill="url(#ag${esc(s.id)})"/><polyline points="${pts}" fill="none" stroke="var(--ac)" stroke-width="2.5" vector-effect="non-scaling-stroke"/></svg><div class="ax">${["Jan", "Feb", "Mar", "Apr", "May", "Jun"].map((m) => `<span>${m}</span>`).join("")}</div></div>
${rw.length ? `<div class="arows">${rw.map(([t, d, fl, tn], i) => `<div class="ar"><i style="background:${["#6366f1", "#0ea5e9", "#f59e0b", "#10b981"][i % 4]}">${esc(initials(stripHL(t ?? "")).slice(0, 1))}</i><span><b>${E(t ?? "", c)}</b>${d ? `<em>${E(d, c)}</em>` : ""}</span>${fl ? `<span class="flag f-${tone(fl, tn)}">${E(fl, c)}</span>` : ""}</div>`).join("")}</div>` : ""}
</div></div></div>`;
}
/** Logo names for a block: its own list, else the page's logo strip; never the visiting company's own. */
export function logoNames(s: Section, key: string, c: Ctx): string[] {
  const own = c.o.account?.name.toLowerCase();
  let names = lines(W(s, key, c));
  if (!names.length) { const l = c.sections.find((x) => x.kind === "logos"); if (l) names = lines(W(l, "names", c)); }
  return names.filter((n) => !own || stripHL(n).toLowerCase() !== own);
}
/** Numbers for a block: its own list, else the page's numbers or case-study numbers. */
export function statRows(s: Section, key: string, c: Ctx): string[][] {
  let r = items(s, key, c);
  if (!r.length) { const n = c.sections.find((x) => x.kind === "numbers"); if (n) r = items(n, "items", c); }
  if (!r.length) { const k = c.sections.find((x) => x.kind === "case"); if (k) r = items(k, "stats", c); }
  return r.slice(0, 4);
}
export const yes = (v: string) => /^(✓|✔|yes|y|true|included)$/i.test(stripHL(v).trim());
export const no = (v: string) => /^(–|-|—|✗|✕|×|x|no|none|n\/a)$/i.test(stripHL(v).trim());
export const ICK = `<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
export const IX = `<svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>`;
export const PLAY = `<svg viewBox="0 0 24 24" width="26" height="26" aria-hidden="true"><path d="M8 5.5v13l11-6.5z" fill="currentColor"/></svg>`;
export const cell = (v: string, c: Ctx) => (yes(v) ? `<span class="yn y">${ICK}</span>` : no(v) ? `<span class="yn n">${IX}</span>` : E(v, c));
/** A small product-style picture for a point with no image of its own: bars, a checked list or a ring, in the accent. */
export function mock(i: number, title: string, c: Ctx): string {
  const t = E(title, c);
  if (i % 3 === 0) return `<div class="mck"><div class="mkh"><b>${t}</b><span>This quarter</span></div><div class="bars">${[38, 56, 44, 70, 62, 88].map((h, j) => `<i style="height:${h}%"${j === 5 ? ' class="on"' : ""}></i>`).join("")}</div></div>`;
  if (i % 3 === 1) return `<div class="mck"><div class="mkh"><b>${t}</b><span>Today</span></div>${[["Q4 planning review", "Dec 4", "Owner set"], ["Vendor onboarding", "Dec 9", "Done"], ["Security review", "Dec 12", "Shared"], ["Budget sign-off", "Dec 18", "Needs a look"]].map(([a, d, st], j) => `<div class="mkr"><span class="yn ${j < 3 ? "y" : "w"}">${j < 3 ? ICK : "!"}</span><span class="mkt"><b>${a}</b> · ${d}</span><span class="mks${j < 3 ? "" : " w"}">${st}</span></div>`).join("")}</div>`;
  return `<div class="mck"><div class="mkh"><b>${t}</b><span>Live</span></div><div class="ring"><span style="background:conic-gradient(var(--ac) 0 74%,var(--acs) 74% 100%)"><b>74%</b></span><div>${[["On track", "74%"], ["Needs a look", "18%"], ["At risk", "8%"]].map(([l, v], j) => `<p><i style="background:${["var(--ac)", "#f5b84a", "#ef6b61"][j]}"></i><span class="mkt">${l}</span><b class="mkv">${v}</b></p>`).join("")}</div></div></div>`;
}
export const BOOK = (ed: string, title: string, meta: string, brandName: string) => `<div class="book"><div class="bk"><span class="ed">${ed}</span><b>${title}</b><span class="meta">${meta}</span><span class="bn">${brandName}</span><span class="mk"></span><span class="mk2"></span></div></div>`;
