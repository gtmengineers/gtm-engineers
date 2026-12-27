// Landing page renderer (lib/lp-render.ts): each section kind's default drawing (top bar, hero, case study, ebook, and the
// simple kinds); a non-default layout goes to ./layouts.
import type { Section } from "../lp";
import { stripHL } from "../abm-lp-tags";
import { defaultLayout, layoutOf } from "../lp-layouts";
import { mockKind, photoImg, pic } from "../lp-looks";
import { esc, httpsUrl, initials, lines, link, tint } from "./helpers";
import { E, items, T, W, wrap } from "./text";
import { brandMark, companyMark, logoImgs } from "./marks";
import { appShot, avatarOf, ILLO, wordmark } from "./pictures";
import { formInner, formSec } from "./form";
import { heroLayout, layoutBlock } from "./layouts";
import type { Ctx } from "./types";

const NAV_WORD: Partial<Record<Section["kind"], string>> = { video: "Video", pricing: "Pricing", hero: "Overview", benefits: "Why us", steps: "How it works", case: "Customer story", numbers: "Results", asset: "Playbook", takeaways: "What’s inside", speakers: "Speakers", compare: "Compare", faq: "Questions", form: "Get started", calendar: "Book a time" };

export function nav(s: Section, c: Ctx, auto = false): string {
  const own = items(s, "links", c).filter(([l]) => l);
  const links = own.length ? own.map(([l, h]) => [l!, link(h, "#")]) : c.sections.filter((x) => NAV_WORD[x.kind] && x.kind !== "form").slice(0, 4).map((x) => [x.kind === "asset" ? (stripHL(W(x, "title", c)).split(/[:·]/)[0]!.replace(/^The\s+/i, "").split(" ").slice(-1)[0] || "Playbook") : NAV_WORD[x.kind]!, `#${x.id}`]);
  const firstBtn = c.sections.find((x) => x.kind === "hero");
  const btn = auto ? (firstBtn ? W(firstBtn, "button", c) : "") : W(s, "button", c);
  const href = auto ? link(firstBtn?.f.link, "#form") : link(W(s, "link", c), "#form");
  const L = auto ? "pills" : layoutOf(s);
  const ln = L === "simple" || links.length < 2 ? "" : L === "links" ? `<nav class="nlinks">${links.map(([l, h]) => `<a href="${esc(h)}">${E(l!, c)}</a>`).join("")}</nav>` : `<nav class="pills">${links.map(([l, h]) => `<a href="${esc(h)}">${E(l!, c)}</a>`).join("")}</nav>`;
  const ntc = L === "notice" && W(s, "notice", c) ? `<div class="ntc">${T(s, "notice", c)}<a href="${esc(href)}">${btn ? E(btn, c) : "Learn more"} →</a></div>` : "";
  const inner = `${ntc}<div class="in">${brandMark(c)}${ln}${btn ? `<a class="navcta" href="${esc(href)}">${E(auto ? stripHL(btn) : btn, c)}</a>` : ""}</div>`;
  return auto ? `<header class="nav" data-kind="nav">${inner}</header>` : wrap(s, c, "nav", inner);
}

function hero(s: Section, c: Ctx): string {
  const a = c.o.account; const accent = c.accent;
  const illoKey = stripHL(W(s, "illo", c)).trim().toLowerCase();
  const illo = ILLO[illoKey]?.(tint(accent, .28), tint(accent, .16)) ?? "";
  const co = a ? `<div class="cobrand"><span class="colog">${httpsUrl(c.brand.logoUrl) ? logoImgs(c.brand) : `<i style="background:var(--bm)">${esc(initials(c.brand.name).slice(0, 1))}</i>`}${esc(c.brand.name)}</span><span class="x">×</span><span class="colog">${companyMark(c)}${esc(a.name)}</span></div>` : "";
  const hl = W(s, "accent", c);
  const h1 = `<h1${c.o.editable ? ` data-k="${esc(s.id)}.headline"` : ""}>${E(W(s, "headline", c), c)}${hl ? `${/\s$/.test(W(s, "headline", c)) || !W(s, "headline", c) ? "" : " "}<span class="hl"${c.o.editable ? ` data-k="${esc(s.id)}.accent"` : ""}>${E(hl, c)}</span>` : ""}</h1>`;
  const b1 = W(s, "button", c), b2 = W(s, "button2", c);
  const ctas = b1 || b2 ? `<div class="ctas">${b1 ? `<a class="cta1" href="${esc(link(W(s, "link", c), "#form"))}">${E(b1, c)}</a>` : ""}${b2 ? `<a class="cta2" href="${esc(link(W(s, "link2", c), "#"))}">${E(b2, c)}</a>` : ""}</div>` : "";
  const img = pic(W(s, "image", c));
  const kpis = items(s, "kpis", c).slice(0, 3), rows = items(s, "rows", c).slice(0, 4);
  const ics = [accent, tint(accent, .75, "#000000"), tint(accent, .6, "#0f172a")];
  let right = "";
  if (img) right = img.startsWith("/") ? photoImg(img, { cls: "himg", w: 1200, h: 800, first: true, sizes: "(max-width: 720px) 100vw, 520px" }) : `<img class="himg" src="${esc(img)}" alt="" referrerpolicy="no-referrer">`;
  else if (mockKind(W(s, "mock", c))) right = appShot(s, c);
  else if (kpis.length || rows.length || W(s, "shot_title", c)) {
    right = `<div class="pshot" data-name="Product shot"><div class="top"><span class="dot3"><i></i><i></i><i></i></span><span class="ttl">${a ? companyMark(c, true) : ""}${T(s, "shot_title", c)}</span></div>${kpis.length ? `<div class="kpis">${kpis.map(([b, l]) => `<div class="kpi"><b>${E(b ?? "", c)}</b><span>${E(l ?? "", c)}</span></div>`).join("")}</div>` : ""}<div class="rows">${rows.map(([t, d, fl, tone], i) => `<div class="rw"><span class="ic" style="background:${ics[i % 3]}">${esc(initials(stripHL(t ?? "")).slice(0, 1))}</span><div><div>${E(t ?? "", c)}</div>${d ? `<div class="s">${E(d, c)}</div>` : ""}</div>${fl ? `<span class="flag f-${/^(ok|warn|risk|info)$/.test(tone ?? "") ? tone : /risk|missing|penalty/i.test(fl) ? "risk" : /clean|saved|audit|ok|done|approved/i.test(fl) ? "ok" : "warn"}">${E(fl, c)}</span>` : ""}</div>`).join("")}</div></div>`;
  } else right = `<div class="pshot" aria-hidden="true"><div class="top"><span class="dot3"><i></i><i></i><i></i></span><span class="sk" style="width:40%"></span></div><div class="kpis"><div class="kpi"><span class="sk" style="width:60%;height:16px"></span></div><div class="kpi"><span class="sk" style="width:50%;height:16px"></span></div><div class="kpi"><span class="sk" style="width:55%;height:16px"></span></div></div><div class="rows">${[80, 65, 72].map((w) => `<div class="rw"><span class="ic" style="background:${tint(accent, .5)}"></span><span class="sk" style="width:${w}%"></span><span class="sk" style="width:44px"></span></div>`).join("")}</div></div>`;
  const L = layoutOf(s);
  if (L === "split") return wrap(s, c, "hero", `<div class="heroBg">${illo}</div><div class="in"><div>${co}${T(s, "eyebrow", c, "div", "eyebrow")}${h1}${T(s, "sub", c, "p", "heroSub")}${ctas}${T(s, "note", c, "div", "prep")}</div>${right}</div>`, ` id="${esc(s.id)}"`);
  return heroLayout(L, s, c, { co, h1, ctas, shot: right, illoKey, kpis });
}

function caseStudy(s: Section, c: Ctx): string {
  let stats = items(s, "stats", c).slice(0, 4);
  if (!stats.length && W(s, "metric", c)) stats = [[W(s, "metric", c), W(s, "label", c)]];
  const q = W(s, "quote", c), who = W(s, "who", c);
  const [nm, ...role] = stripHL(who).split("·").map((x) => x.trim());
  const quote = q ? `<div class="quote"><span class="av">${esc(avatarOf(who))}</span><div><p>“${E(q, c)}”</p>${who ? `<small><b>${esc(nm ?? "")}</b>${role.length ? ` · ${esc(role.join(" · "))}` : ""}</small>` : ""}</div></div>` : "";
  const right = stats.length ? `<div class="steps4">${stats.map(([b, l], i) => `<div class="stepc${i === stats.length - 1 ? " win" : ""}"><span class="n">${String(i + 1).padStart(2, "0")}</span><b>${E(b ?? "", c)}</b><span>${E(l ?? "", c)}</span></div>`).join("")}</div>` : "<div></div>";
  return wrap(s, c, "case", `<div class="in"><div class="casep"><div>${T(s, "label", c, "div", "lbl")}${T(s, "title", c, "h2")}${T(s, "body", c, "p", "body")}${quote}</div>${right}</div></div>`, ` id="${esc(s.id)}"`);
}
function asset(s: Section, c: Ctx): string {
  const ed = W(s, "edition", c) || c.o.version?.edition || `${c.brand.name} playbook`;
  const title = W(s, "title", c);
  return wrap(s, c, "asset", `<div class="in"><div class="assetp"><div class="cover"><span class="ed">${E(ed, c)}</span><b>${E(title.split(":")[0] ?? title, c)}</b><span class="meta">${E(W(s, "meta", c), c)}</span><span class="mk"></span></div>
<div>${T(s, "title", c, "h2", "at")}<ul>${lines(W(s, "items", c)).map((x) => `<li>${E(x, c)}</li>`).join("")}</ul></div>${formInner(s, c, "form_title")}</div></div>`, ` id="${esc(s.id)}"`);
}

export function block(s: Section, c: Ctx): string {
  const h2 = (k = "title") => T(s, k, c, "h2");
  const L = layoutOf(s);
  if (L !== defaultLayout(s.kind) || s.kind === "video" || s.kind === "footer" || s.kind === "pricing") { const x = layoutBlock(L, s, c); if (x) return x; }
  switch (s.kind) {
    case "nav": return nav(s, c);
    case "hero": return hero(s, c);
    case "logos": {
      const own = c.o.account?.name.toLowerCase();
      const names = lines(W(s, "names", c)).filter((n) => !own || stripHL(n).toLowerCase() !== own);
      return wrap(s, c, "logos", `<div class="in">${T(s, "title", c, "div", "t")}<div class="row">${names.map((n) => { const u = httpsUrl(n); return u ? `<span class="wm"><img src="${esc(u)}" alt="" referrerpolicy="no-referrer"></span>` : `<span class="wm">${wordmark(n, c)}</span>`; }).join("")}</div></div>`);
    }
    case "case": return caseStudy(s, c);
    case "asset": return asset(s, c);
    case "problem": return wrap(s, c, "sec", `<div class="in" style="max-width:860px">${h2()}${T(s, "body", c, "p", "heroSub")}</div>`);
    case "benefits": case "steps": return wrap(s, c, "sec", `<div class="in">${h2()}${T(s, "sub", c, "p", "secSub")}<div class="cards">${items(s, "items", c).map(([a, b], i) => `<div class="card"><span class="num">${s.kind === "steps" ? i + 1 : "✓"}</span><h3>${E(a ?? "", c)}</h3>${b ? `<p>${E(b, c)}</p>` : ""}</div>`).join("")}</div></div>`, ` id="${esc(s.id)}"`);
    case "numbers": return wrap(s, c, "sec soft", `<div class="in">${h2()}<div class="cards">${items(s, "items", c).map(([a, b]) => `<div class="card"><div class="big">${E(a ?? "", c)}</div><p>${E(b ?? "", c)}</p></div>`).join("")}</div></div>`, ` id="${esc(s.id)}"`);
    case "quote": { const who = W(s, "who", c); return wrap(s, c, "sec", `<div class="in"><div class="qbig"><blockquote>“${E(W(s, "quote", c), c)}”</blockquote>${who ? `<div class="who"><span class="av">${esc(avatarOf(who))}</span>${E(who, c)}</div>` : ""}</div></div>`); }
    case "compare": return wrap(s, c, "sec", `<div class="in">${h2()}<table><thead><tr><th></th><th>${esc(c.brand.name || "Us")}</th><th>${E(W(s, "them", c), c)}</th></tr></thead><tbody>${items(s, "rows", c).map(([a, b, d]) => `<tr><td>${E(a ?? "", c)}</td><td class="us">${E(b ?? "", c)}</td><td>${E(d ?? "", c)}</td></tr>`).join("")}</tbody></table></div>`, ` id="${esc(s.id)}"`);
    case "speakers": return wrap(s, c, "sec", `<div class="in">${h2()}${T(s, "when", c, "div", "lbl")}<div class="cards" style="margin-top:16px">${items(s, "items", c).map(([a, b]) => `<div class="card" style="grid-template-columns:44px 1fr;align-items:center"><span class="av">${esc(initials(a ?? ""))}</span><div><h3>${E(a ?? "", c)}</h3><p>${E(b ?? "", c)}</p></div></div>`).join("")}</div></div>`, ` id="${esc(s.id)}"`);
    case "takeaways": return wrap(s, c, "sec", `<div class="in" style="max-width:860px">${h2()}<ul class="tk">${lines(W(s, "items", c)).map((x) => `<li>${E(x, c)}</li>`).join("")}</ul></div>`, ` id="${esc(s.id)}"`);
    case "form": return formSec(s, c);
    case "calendar": return wrap(s, c, "sec soft", `<div class="in" style="text-align:center">${h2()}${W(s, "who", c) ? `<p class="muted">You’ll meet ${E(W(s, "who", c), c)}.</p>` : ""}${W(s, "link", c) ? `<a class="cta1" href="${esc(link(W(s, "link", c)))}" rel="noopener">${E(W(s, "button", c) || "Book a time", c)}</a>` : `<div class="note2">[Add your booking link]</div>`}</div>`, ` id="book"`);
    case "tour": return wrap(s, c, "sec soft", `<div class="in" style="text-align:center">${h2()}${W(s, "link", c) ? `<a class="cta1" href="${esc(link(W(s, "link", c)))}" rel="noopener">${E(W(s, "button", c) || "Open the tour", c)}</a>` : `<div class="note2">[Add your product tour link]</div>`}</div>`, ` id="tour"`);
    case "cta": return wrap(s, c, "foot", `<div class="in">${h2()}${W(s, "button", c) ? `<a class="cta1" href="${esc(link(W(s, "link", c), "#form"))}">${E(W(s, "button", c), c)}</a>` : ""}</div>`);
    case "faq": return wrap(s, c, "sec", `<div class="in" style="max-width:860px"><h2${c.o.editable ? ` data-k="${esc(s.id)}.title"` : ""}>${E(W(s, "title", c) || "Questions", c)}</h2>${items(s, "items", c).map(([a, b]) => `<details><summary>${E(a ?? "", c)}</summary><p>${E(b ?? "", c)}</p></details>`).join("")}</div>`, ` id="${esc(s.id)}"`);
  }
  return "";
}
