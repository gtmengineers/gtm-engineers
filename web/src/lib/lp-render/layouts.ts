// Landing page renderer (lib/lp-render.ts): every kind's non-default layouts (lib/lp-layouts.ts), plus footers and pricing.
import type { Section } from "../lp";
import { stripHL } from "../abm-lp-tags";
import { iconFor, photoImg, pic } from "../lp-looks";
import { esc, httpsUrl, initials, inkOf, lines, link, tint } from "./helpers";
import { E, items, sid_, T, W, wrap } from "./text";
import { brandMark, logoImgs } from "./marks";
import { appShot, avatarOf, BOOK, cell, face, ICK, ILLO, IX, logoNames, mini, mock, no, PLAY, STARS, statRows, subList, wmark, yes } from "./pictures";
import { formInner } from "./form";
import type { Ctx } from "./types";

export type HeroBits = { co: string; h1: string; ctas: string; shot: string; illoKey: string; kpis: string[][] };
export function heroLayout(L: string, s: Section, c: Ctx, b: HeroBits): string {
  const id = sid_(s); const a = c.o.account;
  const eb = T(s, "eyebrow", c, "div", "eyebrow"), sub = T(s, "sub", c, "p", "heroSub"), note = T(s, "note", c, "div", "prep");
  const words = `${b.co}${eb}${b.h1}${sub}${b.ctas}${note}`;
  const H = (cls: string, inner: string, bg = `<div class="heroBg"></div>`) => wrap(s, c, `hero ${cls}`, `${bg}${inner}`, id);
  switch (L) {
    case "center": {
      const [, , k3] = b.kpis; const r1 = items(s, "rows", c)[1];
      const img = pic(W(s, "image", c));
      return H("hctr", `<div class="in"><div class="hw">${words}</div><div class="hshot">${img ? (img.startsWith("/") ? photoImg(img, { cls: "himg", w: 1200, h: 800, first: true, sizes: "(max-width: 1180px) 100vw, 1100px" }) : `<img class="himg" src="${esc(img)}" alt="" width="1200" height="750" referrerpolicy="no-referrer">`) : appShot(s, c)}${!img && k3 ? `<div class="fc f1"><b>${E(k3[0] ?? "", c)}</b><span>${E(k3[1] ?? "", c)}</span></div>` : ""}${!img && r1 ? `<div class="fc f2"><span class="yn y">${ICK}</span><span><b>${E(r1[0] ?? "", c)}</b><em class="t-${/risk|missing|late/i.test(stripHL(r1[2] ?? "")) || r1[3] === "risk" ? "risk" : /review|warn|due/i.test(stripHL(r1[2] ?? "")) || r1[3] === "warn" ? "warn" : "ok"}">${E(r1[2] ?? "", c)}</em></span></div>` : ""}</div></div>`);
    }
    case "form": {
      const pts = lines(W(s, "points", c));
      return H("", `<div class="in"><div>${b.co}${eb}${b.h1}${sub}${pts.length ? `<ul class="tk">${pts.map((x) => `<li>${E(x, c)}</li>`).join("")}</ul>` : ""}${note}</div><div class="hform">${formInner(s, c, "form_title", "fields", "button", "_")}</div></div>`);
    }
    case "logos": {
      const names = logoNames(s, "logos", c).slice(0, 8);
      return H("hctr", `<div class="in"><div class="hw">${words}</div>${names.length ? `<div class="hwall">${names.map((n) => wmark(n, c)).join("")}</div>` : ""}</div>`);
    }
    case "dark": { const img = pic(W(s, "image", c)); return H("hdark", `<div class="in"><div>${words}</div><div class="glowbox">${img ? (img.startsWith("/") ? photoImg(img, { cls: "himg", w: 1200, h: 800, first: true, sizes: "(max-width: 720px) 100vw, 560px" }) : `<img class="himg" src="${esc(img)}" alt="" width="1200" height="750" referrerpolicy="no-referrer">`) : appShot(s, c, true)}</div></div>`, `<div class="heroBg"><i class="g1"></i><i class="g2"></i><i class="grid"></i></div>`); }
    case "picture": {
      const img = pic(W(s, "image", c));
      const art = ILLO[b.illoKey]?.(tint(c.accent, .34), tint(c.accent, .18)) ?? ILLO.office!(tint(c.accent, .34), tint(c.accent, .18));
      const [k1, k2] = b.kpis;
      const chip = (k: string[] | undefined, cls: string) => (k ? `<div class="pchip ${cls}"><b>${E(k[0] ?? "", c)}</b><span>${E(k[1] ?? "", c)}</span></div>` : "");
      return H("", `<div class="in"><div>${words}</div><div class="hpic">${img ? (img.startsWith("/") ? photoImg(img, { w: 1200, h: 800, first: true, sizes: "(max-width: 720px) 100vw, 560px" }) : `<img src="${esc(img)}" alt="" referrerpolicy="no-referrer">`) : `<div class="art">${art}</div>`}${chip(k1, "c1")}${chip(k2, "c2")}</div></div>`);
    }
    case "video": {
      const img = pic(W(s, "image", c)); const href = link(W(s, "video", c), "#");
      return H("hctr", `<div class="in"><div class="hw">${words}</div><a class="vframe" href="${esc(href)}"${href.startsWith("http") ? ' target="_blank" rel="noopener"' : ""}>${img ? (img.startsWith("/") ? photoImg(img, { w: 1200, h: 800, first: true, alt: "Play the video", sizes: "(max-width: 1100px) 100vw, 980px" }) : `<img src="${esc(img)}" alt="" referrerpolicy="no-referrer">`) : b.kpis.length || W(s, "rows", c) || W(s, "shot_title", c) ? `<div class="vpost">${appShot(s, c)}</div>` : `<div class="vgen"><span class="vb">${brandMark(c)}</span><span class="vt">${E([W(s, "headline", c), W(s, "accent", c)].filter(Boolean).join(" "), c)}</span></div>`}<span class="vshade"></span><span class="play">${PLAY}</span></a></div>`);
    }
    case "cobrand": {
      const pn = a ? esc(a.name) : E(W(s, "partner", c), c); const pname = a ? a.name : stripHL(W(s, "partner", c));
      const mine = httpsUrl(c.brand.logoUrl) ? logoImgs(c.brand) : `<i style="background:var(--bm)">${esc(initials(c.brand.name).slice(0, 1))}</i>`;
      const theirs = a && httpsUrl(a.logo) ? `<img src="${esc(httpsUrl(a.logo))}" alt="" referrerpolicy="no-referrer">` : `<i style="background:${inkOf(pname || "?")}">${esc(initials(pname || "?"))}</i>`;
      return H("hctr hco", `<div class="in"><div class="hw"><div class="lock"><span class="lt">${mine}<span>${esc(c.brand.name)}</span></span><span class="x">×</span><span class="lt">${theirs}<span${c.o.editable && !a ? ` data-k="${esc(s.id)}.partner"` : ""}>${pn}</span></span></div>${eb}${b.h1}${sub}${b.ctas}${note}</div>${b.kpis.length || W(s, "rows", c) ? `<div class="hshot">${appShot(s, c)}</div>` : ""}</div>`, `<div class="heroBg"><i class="g1"></i><i class="g2" style="background:${inkOf(pname || "?")}"></i></div>`);
    }
    case "stats": {
      const st = statRows(s, "stats", c);
      return H("hctr", `<div class="in"><div class="hw">${words}</div>${st.length ? `<div class="hstats">${st.map(([x, l]) => `<div><b>${E(x ?? "", c)}</b><span>${E(l ?? "", c)}</span></div>`).join("")}</div>` : ""}</div>`);
    }
    case "ebook": {
      const head = [W(s, "headline", c), W(s, "accent", c)].filter(Boolean).join(" "), ed = c.o.version?.edition || W(s, "eyebrow", c) || "Free report";
      return H("hbook", `<div class="in"><div>${words}</div>${BOOK(E(ed, c), E(head.split(":")[0]! || head, c), E(W(s, "meta", c), c), esc(c.brand.name))}</div>`, `<div class="heroBg"><i class="g1"></i></div>`);
    }
  }
  return "";
}

const SOCIAL: [RegExp, string, string][] = [
  [/linkedin\./i, "LinkedIn", `<path d="M4.98 3.5a2.5 2.5 0 11-.02 5 2.5 2.5 0 01.02-5zM3 9h4v12H3zM9 9h3.8v1.7h.05c.53-1 1.83-2.05 3.77-2.05C20.6 8.65 21 11.3 21 14.7V21h-4v-5.6c0-1.34-.03-3.06-1.86-3.06-1.87 0-2.15 1.46-2.15 2.96V21H9z"/>`],
  [/(twitter|x)\.com/i, "X", `<path d="M17.5 3h3.1l-6.8 7.8L22 21h-6.3l-4.9-6.4L5.2 21H2.1l7.3-8.3L1.8 3h6.4l4.4 5.9zm-1.1 16.2h1.7L7.7 4.7H5.9z"/>`],
  [/youtube\./i, "YouTube", `<path d="M23 7.5a3 3 0 00-2.1-2.1C19 5 12 5 12 5s-7 0-8.9.4A3 3 0 001 7.5 31 31 0 00.6 12a31 31 0 00.4 4.5 3 3 0 002.1 2.1C5 19 12 19 12 19s7 0 8.9-.4a3 3 0 002.1-2.1 31 31 0 00.4-4.5 31 31 0 00-.4-4.5zM9.8 15.2V8.8L15.5 12z"/>`],
  [/github\./i, "GitHub", `<path d="M12 .5a11.5 11.5 0 00-3.6 22.4c.6.1.8-.3.8-.6v-2c-3.2.7-3.9-1.5-3.9-1.5-.5-1.3-1.3-1.7-1.3-1.7-1-.7.1-.7.1-.7 1.2.1 1.8 1.2 1.8 1.2 1 1.8 2.8 1.3 3.5 1 .1-.8.4-1.3.7-1.6-2.6-.3-5.3-1.3-5.3-5.7 0-1.3.5-2.3 1.2-3.1-.1-.3-.5-1.5.1-3.2 0 0 1-.3 3.2 1.2a11 11 0 015.8 0C17.3 4 18.3 4.3 18.3 4.3c.6 1.7.2 2.9.1 3.2.8.8 1.2 1.8 1.2 3.1 0 4.4-2.7 5.4-5.3 5.7.4.4.8 1.1.8 2.2v3.3c0 .3.2.7.8.6A11.5 11.5 0 0012 .5z"/>`],
];
function footerBlock(L: string, s: Section, c: Ctx): string {
  const groups = new Map<string, [string, string][]>();
  for (const [g, l, h] of items(s, "links", c)) { if (!g || !l) continue; if (!groups.has(g)) groups.set(g, []); groups.get(g)!.push([l, link(h, "#")]); }
  const soc = lines(W(s, "social", c)).map((u) => httpsUrl(u)).filter(Boolean).map((u) => { const m = SOCIAL.find(([re]) => re.test(u)); return m ? `<a href="${esc(u)}" aria-label="${m[1]}" rel="noopener"><svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true">${m[2]}</svg></a>` : ""; }).join("");
  const legalLinks = items(s, "legal_links", c).filter(([l]) => l).map(([l, h]) => `<a href="${esc(link(h, "#"))}">${E(l!, c)}</a>`).join("");
  const legal = `<div class="flegal"><span>${E(W(s, "legal", c) || `© ${new Date().getFullYear()} ${c.brand.name}`, c)}</span>${legalLinks ? `<nav aria-label="Legal">${legalLinks}</nav>` : ""}${soc ? `<span class="fsoc">${soc}</span>` : ""}</div>`;
  const cols = [...groups.entries()].map(([g, ls]) => `<nav aria-label="${esc(stripHL(g))}"><p class="fh">${E(g, c)}</p>${ls.map(([l, h]) => `<a href="${esc(h)}">${E(l, c)}</a>`).join("")}</nav>`).join("");
  if (L === "simple") return wrap(s, c, "ftr fsimple", `<div class="in"><div class="frow">${brandMark(c)}<nav class="fl" aria-label="Footer">${[...groups.values()].flat().slice(0, 6).map(([l, h]) => `<a href="${esc(h)}">${E(l, c)}</a>`).join("")}</nav>${soc ? `<span class="fsoc">${soc}</span>` : ""}</div>${legal.replace(/<span class="fsoc">[\s\S]*?<\/span><\/div>$/, "</div>")}</div>`);
  if (L === "cta") { const b = W(s, "button", c); return wrap(s, c, "ftr fcta", `<div class="in"><div class="fbig"><p class="fbt">${E(W(s, "title", c), c)}</p>${b ? `<a class="cta1" href="${esc(link(W(s, "link", c), "#form"))}">${E(b, c)}</a>` : ""}</div><div class="fcols">${`<div class="fbrand">${brandMark(c)}${T(s, "tagline", c, "p", "ftag")}</div>`}${cols}</div>${legal}</div>`); }
  return wrap(s, c, "ftr", `<div class="in"><div class="fcols"><div class="fbrand">${brandMark(c)}${T(s, "tagline", c, "p", "ftag")}</div>${cols}</div>${legal}</div>`);
}
function pricingBlock(L: string, s: Section, c: Ctx): string {
  const plans = items(s, "plans", c).slice(0, 4);
  const card = ([name, price, per, feats, btn, flag]: string[]) => { const hot = /featured|popular|best|yes/i.test(stripHL(flag ?? "")); return `<div class="pc${hot ? " hot" : ""}">${hot ? `<span class="pop">Most popular</span>` : ""}<h3>${E(name ?? "", c)}</h3><p class="pp"><b>${E(price ?? "", c)}</b>${per ? `<span>${E(per, c)}</span>` : ""}</p><a class="${hot ? "cta1" : "cta2"}" href="#form">${E(btn || "Get started", c)}</a><ul class="tk">${String(feats ?? "").split(";").map((x) => x.trim()).filter(Boolean).map((x) => `<li>${E(x, c)}</li>`).join("")}</ul></div>`; };
  return wrap(s, c, `sec prc${L === "dark" ? " prdk" : ""}`, `<div class="in"><div class="hd ctr">${T(s, "title", c, "h2")}${T(s, "sub", c, "p", "secSub")}</div><div class="pcs n${plans.length}">${plans.map(card).join("")}</div>${T(s, "note", c, "p", "pnote")}</div>`, sid_(s));
}

export function layoutBlock(L: string, s: Section, c: Ctx): string {
  const h2 = (k = "title") => T(s, k, c, "h2"); const id = sid_(s);
  const lbl = T(s, "label", c, "div", "lbl");
  if (s.kind === "footer") return footerBlock(L, s, c);
  if (s.kind === "pricing") return pricingBlock(L, s, c);
  switch (s.kind) {
    case "logos": {
      const names = logoNames(s, "names", c); const t = T(s, "title", c, "div", "t");
      if (L === "grid") return wrap(s, c, "logos", `<div class="in">${t}<div class="lgrid" style="--n:${names.length > 6 ? Math.ceil(names.length / 2) : Math.max(names.length, 1)}">${names.map((n) => wmark(n, c)).join("")}</div></div>`);
      if (L === "marquee") {
        const fill = names.length ? Array.from({ length: Math.max(10, names.length) }, (_, i) => [names[i % names.length]!, i >= names.length] as const) : [];
        const half = Math.ceil(fill.length / 2);
        // Repeats only fill the desktop wall; phones show each name once, wrapped, nothing cut at the edges.
        return wrap(s, c, "logos", `<div class="in">${t}<div class="mq">${[fill.slice(0, half), fill.slice(half)].map((r) => `<div class="mqr">${r.map(([n, dup]) => (dup ? wmark(n, c).replace('class="wm wm2"', 'class="wm wm2 dup" aria-hidden="true"') : wmark(n, c))).join("")}</div>`).join("")}</div></div>`);
      }
      if (L === "quote") {
        const q = W(s, "quote", c), who = W(s, "who", c);
        return wrap(s, c, "logos", `<div class="in"><div class="lq"><div>${q ? `<blockquote>“${E(q, c)}”</blockquote>` : ""}${who ? `<div class="who">${face(who, W(s, "image", c), 44) || `<span class="av">${esc(avatarOf(who))}</span>`}${E(who, c)}</div>` : ""}</div><div>${t}<div class="lgrid g3">${names.slice(0, 6).map((n) => wmark(n, c)).join("")}</div></div></div></div>`);
      }
      return "";
    }
    case "case": {
      let stats = items(s, "stats", c).slice(0, 4);
      if (!stats.length && W(s, "metric", c)) stats = [[W(s, "metric", c), ""]];
      const q = W(s, "quote", c), who = W(s, "who", c);
      const [nm, ...role] = stripHL(who).split("·").map((x) => x.trim());
      const whoH = who ? `<div class="who">${face(who, W(s, "image", c), 44) || `<span class="av">${esc(avatarOf(who))}</span>`}<span><b>${esc(nm ?? "")}</b>${role.length ? `<br>${esc(role.join(" · "))}` : ""}</span></div>` : "";
      const statRow = (cls: string) => (stats.length ? `<div class="${cls}">${stats.map(([x, l]) => `<div><b>${E(x ?? "", c)}</b><span>${E(l ?? "", c)}</span></div>`).join("")}</div>` : "");
      if (L === "stats") return wrap(s, c, "sec case2", `<div class="in"><div class="hd">${lbl}${h2()}</div>${statRow("srow")}<div class="two">${T(s, "body", c, "p", "body")}${q ? `<div class="qcard"><p>“${E(q, c)}”</p>${whoH}</div>` : ""}</div></div>`, id);
      if (L === "quote") {
        const [big, ...more] = stats;
        return wrap(s, c, "sec case2", `<div class="in"><div class="cq"><div>${lbl}<blockquote>“${E(q || W(s, "title", c), c)}”</blockquote>${whoH}</div>${big ? `<div class="cqn"><b>${E(big[0] ?? "", c)}</b><span>${E(big[1] ?? "", c)}</span>${more.slice(0, 2).map(([x, l]) => `<p><b>${E(x ?? "", c)}</b> ${E(l ?? "", c)}</p>`).join("")}</div>` : ""}</div></div>`, id);
      }
      if (L === "beforeafter") {
        const side = (k: string) => { const ls = lines(W(s, k, c)); return ls.length > 1 ? `<ul>${ls.map((x) => `<li>${E(x, c)}</li>`).join("")}</ul>` : `<p>${E(ls[0] ?? "", c)}</p>`; };
        return wrap(s, c, "sec case2", `<div class="in"><div class="hd">${lbl}${h2()}</div><div class="ba"><div class="bef"><span class="tag">${IX}The challenge</span>${side("before")}</div><div class="aft"><span class="tag">${ICK}The result</span>${side("after")}${stats.length ? `<div class="chips">${stats.slice(0, 3).map(([x, l]) => `<div><b>${E(x ?? "", c)}</b><span>${E(l ?? "", c)}</span></div>`).join("")}</div>` : ""}</div></div>${q ? `<div class="qline">“${E(q, c)}”${who ? ` <span>— ${E(who, c)}</span>` : ""}</div>` : ""}</div>`, id);
      }
      if (L === "three") {
        const cs = items(s, "cases", c).slice(0, 3);
        return wrap(s, c, "sec case2", `<div class="in"><div class="hd ctr">${lbl}${h2()}</div><div class="three">${cs.map(([co, n, line, im]) => `<div class="mc${pic(im) ? " mcph" : ""}">${pic(im) ? `<div class="mcp">${photoImg(pic(im), { w: 640, h: 400, sizes: "(max-width: 720px) 100vw, 360px" })}</div>` : ""}<div class="co"><i class="cmk" style="background:${inkOf(stripHL(co ?? ""))}">${esc(initials(stripHL(co ?? "")))}</i>${E(co ?? "", c)}</div><b>${E(n ?? "", c)}</b><p>${E(line ?? "", c)}</p></div>`).join("")}</div></div>`, id);
      }
      return "";
    }
    case "benefits": {
      const its = items(s, "items", c); const sub = T(s, "sub", c, "p", "secSub");
      if (L === "rows") return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}${sub}</div><div class="alt">${its.map(([t, d, im, pts], i) => { const u = pic(im); return `<div class="arow"><div><span class="num">${String(i + 1).padStart(2, "0")}</span><h3>${E(t ?? "", c)}</h3>${d ? `<p>${E(d, c)}</p>` : ""}${subList(pts, c)}</div><div class="apic${u.startsWith("/") ? " aph" : ""}">${u ? (u.startsWith("/") ? photoImg(u, { w: 1200, h: 800, sizes: "(max-width: 720px) 100vw, 540px" }) : `<img src="${esc(u)}" alt="" referrerpolicy="no-referrer">`) : mock(i, t ?? "", c)}</div></div>`; }).join("")}</div></div>`, id);
      if (L === "bento") return wrap(s, c, "sec", `<div class="in"><div class="hd">${h2()}${sub}</div><div class="bento n${Math.min(its.length, 5)}">${its.slice(0, 5).map(([t, d, , pts], i) => `<div class="bt${i === 0 ? " bbig" : ""}">${i ? `<span class="ibi">${iconFor(stripHL(t ?? ""), i)}</span>` : ""}<h3>${E(t ?? "", c)}</h3>${d ? `<p>${E(d, c)}</p>` : ""}${i === 0 ? subList(pts, c) : ""}${i === 0 ? mock(0, t ?? "", c) : i === 1 ? mock(2, t ?? "", c) : i === 2 ? mini(5, t ?? "", c) : i === 3 ? mini(3, t ?? "", c) : mini(4, t ?? "", c)}</div>`).join("")}</div></div>`, id);
      if (L === "icons") return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}${sub}</div><div class="ibg n${Math.min(its.length, 6)}">${its.slice(0, 6).map(([t, d, , pts], i) => `<div class="ib"><span class="ibi">${iconFor(stripHL(t ?? ""), i)}</span><h3>${E(t ?? "", c)}</h3>${d ? `<p>${E(d, c)}</p>` : ""}${subList(pts, c)}</div>`).join("")}</div></div>`, id);
      if (L === "visual") return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}${sub}</div><div class="vcg n${Math.min(its.length, 6)}">${its.slice(0, 6).map(([t, d, im, pts], i) => { const u = pic(im); return `<div class="vc"><div class="vz${u ? " vzp" : ""}">${u ? (u.startsWith("/") ? photoImg(u, { w: 640, h: 427, sizes: "(max-width: 720px) 100vw, 360px" }) : `<img src="${esc(u)}" alt="" referrerpolicy="no-referrer">`) : mini(i, t ?? "", c)}</div><div class="vct"><span class="ibi">${iconFor(stripHL(t ?? ""), i)}</span><h3>${E(t ?? "", c)}</h3>${d ? `<p>${E(d, c)}</p>` : ""}${subList(pts, c)}</div></div>`; }).join("")}</div></div>`, id);
      if (L === "checklist") return wrap(s, c, "sec", `<div class="in"><div class="ck2"><div>${h2()}${sub}</div><ul class="tk tkb">${its.map(([t, d]) => `<li><span><b>${E(t ?? "", c)}</b>${d ? `<br>${E(d, c)}` : ""}</span></li>`).join("")}</ul></div></div>`, id);
      return "";
    }
    case "steps": {
      const its = items(s, "items", c);
      if (L === "line") return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}</div><div class="sline">${its.map(([t, d], i) => `<div><span class="dot">${i + 1}</span><h3>${E(t ?? "", c)}</h3>${d ? `<p>${E(d, c)}</p>` : ""}</div>`).join("")}</div></div>`, id);
      if (L === "timeline") return wrap(s, c, "sec", `<div class="in"><div class="tl2"><div>${h2()}</div><ol class="tl">${its.map(([t, d]) => `<li><b>${E(t ?? "", c)}</b>${d ? `<p>${E(d, c)}</p>` : ""}</li>`).join("")}</ol></div></div>`, id);
      if (L === "panel") return wrap(s, c, "sec", `<div class="in"><div class="spanel">${h2()}<div class="cards">${its.map(([t, d], i) => `<div class="card"><span class="num">${i + 1}</span><h3>${E(t ?? "", c)}</h3>${d ? `<p>${E(d, c)}</p>` : ""}</div>`).join("")}</div></div></div>`, id);
      return "";
    }
    case "quote": {
      let qs = items(s, "items", c).filter(([q]) => q);
      if (!qs.length && W(s, "quote", c)) qs = [[W(s, "quote", c), W(s, "who", c)]];
      const card = ([q, who, im]: string[]) => { const [nm, ...role] = stripHL(who ?? "").split("·").map((x) => x.trim()); return `<figure class="qc">${STARS}<blockquote>“${E(q ?? "", c)}”</blockquote>${who ? `<figcaption>${face(who, im, 40) || `<span class="av" style="background:${inkOf(nm ?? "")}">${esc(avatarOf(who))}</span>`}<span><b>${esc(nm ?? "")}</b>${role.length ? `<br>${esc(role.join(" · "))}` : ""}</span></figcaption>` : ""}</figure>`; };
      if (L === "cards") return wrap(s, c, "sec", `<div class="in">${W(s, "title", c) ? `<div class="hd ctr">${h2()}</div>` : ""}<div class="qcards">${qs.slice(0, 3).map(card).join("")}</div></div>`, id);
      if (L === "wall") return wrap(s, c, "sec soft", `<div class="in">${W(s, "title", c) ? `<div class="hd ctr">${h2()}</div>` : ""}<div class="qwall">${qs.slice(0, 9).map(card).join("")}</div></div>`, id);
      if (L === "split") {
        const who = W(s, "who", c); const img = pic(W(s, "image", c)); const [nm, ...role] = stripHL(who).split("·").map((x) => x.trim());
        const por = img && !img.startsWith("/") ? `<img src="${esc(img)}" alt="" referrerpolicy="no-referrer">` : face(who, img, 300, "", nm ?? "");
        // No photo: the quote stands on its own (no initials tile).
        return wrap(s, c, "sec", `<div class="in"><div class="qsplit${por ? "" : " nof"}">${por ? `<div class="por">${por}</div>` : ""}<div><span class="qm">“</span><blockquote>${E(W(s, "quote", c), c)}</blockquote>${who ? `<div class="by"><b>${esc(nm ?? "")}</b>${role.length ? `<span>${esc(role.join(" · "))}</span>` : ""}</div>` : ""}</div></div></div>`, id);
      }
      return "";
    }
    case "numbers": {
      const its = items(s, "items", c).slice(0, 4);
      const grid = `<div class="ngrid n${its.length}">${its.map(([x, l]) => `<div><b>${E(x ?? "", c)}</b><span>${E(l ?? "", c)}</span></div>`).join("")}</div>`;
      if (L === "band") return wrap(s, c, "sec nband", `<div class="in">${W(s, "title", c) ? `<div class="hd ctr">${h2()}</div>` : ""}${grid}</div>`, id);
      if (L === "accent") return wrap(s, c, "sec nacc", `<div class="in">${W(s, "title", c) ? `<div class="hd ctr">${h2()}</div>` : ""}${grid}</div>`, id);
      if (L === "split") return wrap(s, c, "sec", `<div class="in"><div class="nsplit"><div>${h2()}</div>${grid}</div></div>`, id);
      return "";
    }
    case "asset": {
      const ed = W(s, "edition", c) || c.o.version?.edition || `${c.brand.name} playbook`; const title = W(s, "title", c);
      const cover = (cls = "") => `<div class="cover${cls}"><span class="ed">${E(ed, c)}</span><b>${E(title.split(":")[0] ?? title, c)}</b><span class="meta">${E(W(s, "meta", c), c)}</span><span class="mk"></span></div>`;
      const list = `<ul class="tk">${lines(W(s, "items", c)).map((x) => `<li>${E(x, c)}</li>`).join("")}</ul>`;
      if (L === "cover") return wrap(s, c, "asset", `<div class="in"><div class="acov">${cover(" tall")}<div>${T(s, "title", c, "h2", "at")}${list}${formInner(s, c, "form_title")}</div></div></div>`, id);
      if (L === "card") return wrap(s, c, "asset", `<div class="in"><div class="acard"><div class="al">${cover()}<div>${T(s, "title", c, "h2", "at")}${list}</div></div><div class="fcard">${formInner(s, c, "form_title")}</div></div></div>`, id);
      if (L === "inline") return wrap(s, c, "asset", `<div class="in"><div class="ainl">${cover(" mini")}<div class="at">${T(s, "title", c, "h2", "at")}${T(s, "meta", c, "div", "muted")}</div>${formInner(s, c, "_", "fields", "button", "note")}</div></div>`, id);
      return "";
    }
    case "faq": {
      const its = items(s, "items", c); const t = `<h2${c.o.editable ? ` data-k="${esc(s.id)}.title"` : ""}>${E(W(s, "title", c) || "Questions", c)}</h2>`;
      const acc = its.map(([a, b]) => `<details><summary>${E(a ?? "", c)}</summary><p>${E(b ?? "", c)}</p></details>`).join("");
      if (L === "side") return wrap(s, c, "sec", `<div class="in"><div class="fside"><div>${t}</div><div>${acc}</div></div></div>`, id);
      if (L === "grid") return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${t}</div><div class="fgrid">${its.map(([a, b]) => `<div><h3>${E(a ?? "", c)}</h3><p>${E(b ?? "", c)}</p></div>`).join("")}</div></div>`, id);
      return "";
    }
    case "compare": {
      const rows = items(s, "rows", c); const us = esc(c.brand.name || "Us"); const them = E(W(s, "them", c) || "The old way", c);
      if (L === "columns") {
        const li = (thing: string, v: string, mine: boolean) => `<li><span class="yn ${mine ? "y" : "n"}">${mine ? ICK : IX}</span><span>${E(thing, c)}${v && !yes(v) && !no(v) ? `: <b>${E(v, c)}</b>` : ""}</span></li>`;
        return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}</div><div class="vs"><div class="old"><div class="vh">${them}</div><ul>${rows.map(([t, , d]) => li(t ?? "", d ?? "", false)).join("")}</ul></div><div class="new"><div class="vh">${us}</div><ul>${rows.map(([t, b]) => li(t ?? "", b ?? "", true)).join("")}</ul></div></div></div>`, id);
      }
      if (L === "highlight") return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}</div><div class="hlt"><table><thead><tr><th><span style="position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)">Feature</span></th><th class="us"><span>${us}</span></th><th>${them}</th></tr></thead><tbody>${rows.map(([a, b, d]) => `<tr><td>${E(a ?? "", c)}</td><td class="us">${cell(b ?? "", c)}</td><td>${cell(d ?? "", c)}</td></tr>`).join("")}</tbody></table></div></div>`, id);
      return "";
    }
    case "cta": {
      const b1 = W(s, "button", c), b2 = W(s, "button2", c);
      const btns = `<div class="ctas">${b1 ? `<a class="cta1" href="${esc(link(W(s, "link", c), "#form"))}">${E(b1, c)}</a>` : ""}${b2 ? `<a class="cta2" href="${esc(link(W(s, "link2", c), "#"))}">${E(b2, c)}</a>` : ""}</div>`;
      const sub = T(s, "sub", c, "p", "secSub");
      if (L === "card") return wrap(s, c, "sec", `<div class="in"><div class="ccard">${h2()}${sub}${btns}<i class="r1"></i><i class="r2"></i></div></div>`);
      if (L === "split") return wrap(s, c, "sec", `<div class="in"><div class="csplit"><div>${h2()}${sub}</div>${btns}</div></div>`);
      if (L === "form") return wrap(s, c, "sec cform", `<div class="in"><div class="cf"><div>${h2()}${sub}</div>${formInner(s, c, "_", "fields", "button", "note")}</div></div>`);
      return "";
    }
    case "problem": {
      if (L === "split") return wrap(s, c, "sec", `<div class="in"><div class="psplit">${h2()}${T(s, "body", c, "p", "heroSub")}</div></div>`);
      if (L === "callout") return wrap(s, c, "sec", `<div class="in" style="max-width:920px"><div class="pcall"><span class="pi">!</span><div>${h2()}${T(s, "body", c, "p", "heroSub")}</div></div></div>`);
      return "";
    }
    case "speakers": {
      if (L !== "photos") return "";
      const sp = items(s, "items", c).filter(([n]) => n);
      return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${T(s, "when", c, "div", "lbl")}${h2()}</div><div class="spg n${Math.min(sp.length, 4)}">${sp.slice(0, 4).map(([n, role, im]) => { const ph = face(n ?? "", im, 240, "spi", stripHL(n ?? "")); return `<div class="spk">${ph || `<span class="spi spm">${esc(initials(n ?? ""))}</span>`}<h3>${E(n ?? "", c)}</h3>${role ? `<span>${E(role, c)}</span>` : ""}</div>`; }).join("")}</div></div>`, id);
    }
    case "video": {
      const img = pic(W(s, "image", c)); const href = link(W(s, "link", c), "#"); const len = W(s, "length", c);
      const frame = `<a class="vframe" href="${esc(href)}"${href.startsWith("http") ? ' target="_blank" rel="noopener"' : ""}>${img ? (img.startsWith("/") ? photoImg(img, { w: 1200, h: 800, alt: "Play the video", sizes: "(max-width: 1100px) 100vw, 980px" }) : `<img src="${esc(img)}" alt="" referrerpolicy="no-referrer">`) : `<div class="vgen"><span class="vb">${brandMark(c)}</span><span class="vt">${E(stripHL(W(s, "title", c)), c)}</span></div>`}<span class="vshade"></span><span class="play">${PLAY}</span>${len ? `<span class="vlen">${E(len, c)}</span>` : ""}</a>`;
      if (L === "split") { const b = W(s, "button", c); return wrap(s, c, "sec", `<div class="in"><div class="vsplit"><div>${h2()}${T(s, "sub", c, "p", "heroSub")}${b ? `<a class="cta1" href="${esc(href)}">${E(b, c)}</a>` : ""}</div>${frame}</div></div>`, id); }
      return wrap(s, c, "sec", `<div class="in"><div class="hd ctr">${h2()}${T(s, "sub", c, "p", "secSub")}</div><div class="vwide">${frame}</div></div>`, id);
    }
  }
  return "";
}
