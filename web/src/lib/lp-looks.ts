// Page looks, photos and product pictures for lib/lp-render.ts. Pure strings, safe on the server and in the browser.
//   - Photos: free-license photos in public/lp-photos/ (sources in SOURCES.md), served from our own origin. Portraits
//     show only for the fictional sample people; any other name gets a monogram, so a real customer's quote never
//     carries a stranger's face. A picture field always wins.
//   - Product pictures ("mock" on the hero): nine kinds drawn in HTML/CSS/SVG.
//   - Page looks ("look" on the hero) and section backgrounds ("bg"): neutrals, dark/light rhythm, radius and a serif
//     pairing, around the customer's own brand color, which always leads.

// ---- photos ------------------------------------------------------------------------------------------------------------
export const PHOTO_BASE = "/lp-photos/";
const PEOPLE = new Set(["sarah-chen", "marcus-reed", "rachel-foster", "dan-brooks", "lena-ortiz", "jordan-kim", "mark-delaney", "rachel-kim", "emily-carter",
  "michael-grant", "david-morales", "jennifer-walsh", "lauren-price", "chris-taylor"]);
/** Scene photos: key → alt text. Each has a 1200px file and a 640px one (`-640`). */
export const SCENES: Record<string, string> = {
  "team-laptops": "A product team working together at laptops", "team-table": "Colleagues reviewing work around a table", "office-loft": "A bright open-plan office",
  "factory-floor": "A busy, well-lit manufacturing floor", warehouse: "Warehouse aisles with a forklift", lobby: "A corporate office lobby", stage: "A speaker presenting on stage",
  whiteboard: "Two colleagues planning at a whiteboard", "desk-work": "A professional working at a standing desk", "team-huddle": "Three colleagues looking at one laptop",
};
const personSlug = (name: string) => name.toLowerCase().normalize("NFKD").replace(/[^a-z\s-]/g, "").trim().replace(/\s+/g, "-");
/** A company's own uploaded picture ("Your pictures"), served by the app at this path. */
export const OWN_PIC = /^\/api\/lp\/share\/[a-zA-Z0-9_-]{1,64}\/up-[a-z0-9]{8,40}\.(png|jpg|webp)$/;
/** A picture field's value we may show: an https link, one of our own photos (/lp-photos/<name>.webp), or an upload. */
export function pic(v: string | undefined): string {
  const x = String(v ?? "").trim();
  if (/^https:\/\/[^\s"'<>]+$/i.test(x)) return x;
  return /^\/lp-photos\/[a-z0-9-]+\.webp$/.test(x) || OWN_PIC.test(x) ? x : "";
}
/** The portrait for a sample person ("Sarah Chen · VP Operations, Northwind"), else "". */
export function portraitOf(who: string): string {
  const s = personSlug(String(who).split(/[·|,]/)[0] ?? "");
  return PEOPLE.has(s) ? `${PHOTO_BASE}p-${s}.webp` : "";
}
const att = (s: string) => s.replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");
/** An <img> for a photo, sized and lazy by default; our own photos get a srcset. `first`: the hero's picture. */
export function photoImg(src: string, o: { alt?: string; w: number; h: number; cls?: string; sizes?: string; first?: boolean }): string {
  let srcset = "";
  const scene = /^\/lp-photos\/s-([a-z0-9-]+)\.webp$/.exec(src); const face = /^\/lp-photos\/p-([a-z0-9-]+)\.webp$/.exec(src);
  if (scene) srcset = `${PHOTO_BASE}s-${scene[1]}-640.webp 640w, ${src} 1200w`;
  if (face) srcset = `${src} 320w, ${PHOTO_BASE}p-${face[1]}-600.webp 600w`;
  const alt = o.alt ?? (scene ? SCENES[scene[1]!] ?? "" : "");
  return `<img${o.cls ? ` class="${o.cls}"` : ""} src="${att(src)}"${srcset ? ` srcset="${srcset}" sizes="${att(o.sizes ?? `${o.w}px`)}"` : ""} alt="${att(alt)}" width="${o.w}" height="${o.h}"${o.first ? ' fetchpriority="high"' : ' loading="lazy"'} decoding="async"${/^https:/.test(src) ? ' referrerpolicy="no-referrer"' : ""}>`;
}
/** Published files on a customer's own address: our photos load from the app's origin. */
export const absolutePhotos = (html: string, origin: string) => html.replace(/(["\s,])\/(lp-photos|api\/lp\/share)\//g, (_, a, p) => `${a}${origin.replace(/\/$/, "")}/${p}/`);

// ---- icons -------------------------------------------------------------------------------------------------------------
const IC: [RegExp, string][] = [
  [/deadline|remind|alert|notif|never miss|on time/i, `<path d="M12 22a2 2 0 002-2h-4a2 2 0 002 2zM18 16V11a6 6 0 10-12 0v5l-2 2h16z"/>`],
  [/spend|cost|sav|price|revenue|money|\$|budget|roi/i, `<path d="M12 2v20M17 6.5C17 4.6 14.8 3.5 12 3.5S7 4.7 7 6.8c0 4.7 10 2.6 10 7.4 0 2.1-2.2 3.3-5 3.3s-5.2-1.2-5.2-3.2"/>`],
  [/audit|secur|trust|complian|safe|soc 2|risk/i, `<path d="M12 2l8 3v6c0 5-3.4 9.3-8 11-4.6-1.7-8-6-8-11V5z"/><path d="M8.5 12l2.5 2.5 4.5-5"/>`],
  [/one place|everything|single|list|central|all in/i, `<path d="M12 2l10 5-10 5L2 7z"/><path d="M2 12l10 5 10-5M2 17l10 5 10-5"/>`],
  [/team|people|owner|collab|invite|share/i, `<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0113 0M16 4.5a3.5 3.5 0 010 7M18 20a6.5 6.5 0 00-2.5-5.1"/>`],
  [/connect|integrat|sync|tools|import|stack/i, `<path d="M9 7V3M15 7V3M6 7h12v4a6 6 0 01-12 0zM12 17v4"/>`],
  [/report|insight|analy|dashboard|see |track|measure/i, `<path d="M3 3v18h18"/><path d="M7 15l4-4 3 3 5-6"/>`],
  [/fast|speed|minute|quick|instant|automat/i, `<path d="M13 2L4 14h7l-1 8 9-12h-7z"/>`],
  [/search|find|review/i, `<circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/>`],
  [/calendar|schedul|book|week|date/i, `<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M8 3v4M16 3v4"/>`],
  [/support|help|chat|question|talk/i, `<path d="M21 12a8 8 0 01-11.8 7L3 21l2-5.6A8 8 0 1121 12z"/>`],
  [/global|world|site|location|plant|map/i, `<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 010 18M12 3a14 14 0 000 18"/>`],
];
const FALLBACK_IC = [IC[3]![1], IC[6]![1], IC[7]![1], IC[2]![1], IC[4]![1], IC[5]![1]];
export function iconFor(title: string, i: number): string {
  const p = IC.find(([re]) => re.test(title))?.[1] ?? FALLBACK_IC[i % FALLBACK_IC.length]!;
  return `<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${p}</svg>`;
}

// ---- product pictures --------------------------------------------------------------------------------------------------
export const MOCKS = ["dashboard", "analytics", "pipeline", "mobile", "report", "calendar", "map", "chat", "table"] as const;
export type MockKind = (typeof MOCKS)[number];
export const mockKind = (v: string | undefined): MockKind | "" => { const k = String(v ?? "").trim().toLowerCase(); return (MOCKS as readonly string[]).includes(k) ? (k as MockKind) : ""; };
/** Escaped words a picture is drawn from: the hero's shot title, numbers ([value, label]) and rows ([title, detail, flag, tone]). */
export type MockData = { title: string; brand: string; host: string; kpis: string[][]; rows: string[][]; account?: string };
const tone = (fl: string, t?: string) => (/^(ok|warn|risk|info)$/.test(t ?? "") ? t! : /risk|missing|late|overdue/i.test(fl) ? "risk" : /done|ok|signed|saved|paid|live|approved|sent/i.test(fl) ? "ok" : "warn");
const AV = ["#6366f1", "#0ea5e9", "#f59e0b", "#10b981", "#ec4899", "#8b5cf6"];
const bar = (host: string) => `<div class="mxbar"><span class="mxd"><i></i><i></i><i></i></span><span class="mxu">${host}</span></div>`;
const first = (s: string) => (s.replace(/<[^>]+>/g, "").trim()[0] ?? "•").toUpperCase();
function rowsOr(d: MockData, n: number): string[][] {
  // Neutral sample rows: made-up work items, no real brands.
  const base = d.rows.length ? d.rows : [["Q4 planning review", "Due Dec 4", "Review", "warn"], ["Vendor onboarding", "Approved Monday", "Done", "ok"], ["Budget sign-off", "Waiting on 2 people", "Risk", "risk"]];
  const more = [["Team offsite plan", "Owner set · Dec 18", "On track", "ok"], ["Security review", "Due Jan 9", "Review", "warn"], ["Launch checklist", "Shared with the team", "Sent", "ok"]];
  return [...base, ...more].slice(0, n);
}
const kpisOr = (d: MockData) => (d.kpis.length ? d.kpis : [["$1.2M", "Saved this year"], ["37", "Due this month"], ["98%", "On time"]]);

function analytics(d: MockData): string {
  const k = kpisOr(d); const bars = [34, 42, 38, 51, 47, 58, 55, 66, 61, 72, 69, 84];
  const line = bars.map((b, i) => `${i * 36 + 14},${100 - b * 0.9}`).join(" ");
  return `${bar(d.host)}<div class="mxb an"><div class="anm"><div class="anh"><span>${d.title}</span><span class="mxchips"><i class="on">12 mo</i><i>90 d</i><i>30 d</i></span></div>
<div class="anv"><b>${k[0]![0]}</b><em>▲ 18.4%</em><span>${k[0]![1]}</span></div>
<svg class="anc" viewBox="0 0 420 110" preserveAspectRatio="none">${[25, 55, 85].map((y) => `<line x1="0" x2="420" y1="${y}" y2="${y}"/>`).join("")}${bars.map((b, i) => `<rect x="${i * 36 + 4}" y="${108 - b}" width="20" height="${b}" rx="4"${i === 11 ? ' class="on"' : ""}/>`).join("")}<polyline points="${line}"/></svg>
<div class="anx">${["Jan", "Mar", "May", "Jul", "Sep", "Nov"].map((m) => `<span>${m}</span>`).join("")}</div></div>
<div class="ans"><div class="andn"><span style="background:conic-gradient(var(--ac) 0 46%,#7dd3fc 46% 74%,#fbbf24 74% 100%)"><b>${k[1]?.[0] ?? "37"}</b></span><p><i style="background:var(--ac)"></i>Direct<em>46%</em></p><p><i style="background:#7dd3fc"></i>Partners<em>28%</em></p><p><i style="background:#fbbf24"></i>Events<em>26%</em></p></div>
${k.slice(1, 3).map(([v, l], i) => `<div class="ant"><span>${l}</span><b>${v}</b><svg viewBox="0 0 80 22"><polyline points="${i ? "0,16 13,14 26,15 40,9 53,11 66,6 80,4" : "0,18 13,12 26,14 40,8 53,10 66,5 80,6"}"/></svg></div>`).join("")}</div></div>`;
}
function pipeline(d: MockData): string {
  const rs = rowsOr(d, 6); const cols: [string, string[][]][] = [["To review", rs.filter((r) => tone(r[2] ?? "", r[3]) === "warn")], ["At risk", rs.filter((r) => tone(r[2] ?? "", r[3]) === "risk")], ["Done", rs.filter((r) => tone(r[2] ?? "", r[3]) === "ok")]];
  const amt = ["$84,000", "$126,500", "$42,000", "$18,900", "$61,250", "$9,800"];
  let n = 0;
  return `${bar(d.host)}<div class="mxb pl"><div class="plh"><b>${d.title}</b><span class="mxchips"><i class="on">All owners</i><i>This quarter</i></span><span class="avs2">${AV.slice(0, 4).map((c, i) => `<i style="background:${c}">${"JMSA"[i]}</i>`).join("")}</span></div>
<div class="plc">${cols.map(([h, cards], ci) => `<div class="plk"><div class="plkh"><i class="t${ci}"></i>${h}<em>${cards.length || 1}</em></div>${(cards.length ? cards : [rs[ci]!]).slice(0, 3).map((r) => `<div class="plcard"><b>${r[0]}</b><span>${r[1] ?? ""}</span><div class="plf"><strong>${amt[n++ % amt.length]}</strong><span class="flag f-${tone(r[2] ?? "", r[3])}">${r[2] ?? ""}</span><i style="background:${AV[n % AV.length]}">${first(r[0] ?? "")}</i></div></div>`).join("")}</div>`).join("")}</div></div>`;
}
function mobile(d: MockData): string {
  const k = kpisOr(d); const rs = rowsOr(d, 4);
  return `<div class="mbw"><div class="mbn"><span class="mbi">${first(d.brand)}</span><span><b>New update</b>${rs[0]![0]} · ${rs[0]![1] ?? ""}</span></div>
<div class="mbp"><div class="mbs"><div class="mbst"><span>9:41</span><span class="mbsi"><i></i><i></i><i></i></span></div>
<div class="mbhd"><span><em>Good morning</em><b>${d.title}</b></span><span class="mbi">${first(d.brand)}</span></div>
<div class="mbk"><span>${k[0]![1]}</span><b>${k[0]![0]}</b><svg viewBox="0 0 200 40" preserveAspectRatio="none"><polyline points="0,32 25,28 50,30 75,20 100,24 125,14 150,16 175,8 200,6"/></svg></div>
<div class="mbq">${k.slice(1, 3).map(([v, l]) => `<div><b>${v}</b><span>${l}</span></div>`).join("")}</div>
<div class="mbl"><p class="mblh">Today</p>${rs.map((r, i) => `<div class="mbr"><i style="background:${AV[i]}">${first(r[0] ?? "")}</i><span><b>${r[0]}</b><em>${r[1] ?? ""}</em></span><span class="flag f-${tone(r[2] ?? "", r[3])}">${r[2] ?? ""}</span></div>`).join("")}</div>
<div class="mbtab">${["Home", "Tasks", "Reports", "Me"].map((t, i) => `<span${i === 0 ? ' class="on"' : ""}><i></i>${t}</span>`).join("")}</div></div></div>
<div class="mbn mbn2"><b>${k[2]?.[0] ?? "98%"}</b><span>${k[2]?.[1] ?? "On time"}</span></div></div>`;
}
function report(d: MockData): string {
  const k = kpisOr(d); const rs = rowsOr(d, 3); const w = [92, 74, 58, 41];
  return `<div class="rpw"><div class="rpb rpb2"></div><div class="rpb"></div><div class="rpp"><div class="rph"><span class="mbi">${first(d.brand)}</span><span><b>${d.title}</b><em>Prepared ${d.account ? `for ${d.account}` : "for your team"} · Dec 2026</em></span><span class="rpg">Confidential</span></div>
<div class="rpsec"><p class="rpl">Summary</p><i style="width:96%"></i><i style="width:88%"></i><i style="width:70%"></i></div>
<div class="rpkp">${k.map(([v, l]) => `<div><b>${v}</b><span>${l}</span></div>`).join("")}</div>
<div class="rpsec"><p class="rpl">Where the time goes</p>${rs.map((r, i) => `<div class="rpbar"><span>${r[0]}</span><span class="rpt"><i style="width:${w[i]}%"></i></span><em>${w[i]}%</em></div>`).join("")}</div>
<div class="rpcall"><b>Key finding</b><span>${rs[0]![0]}: ${rs[0]![1] ?? ""}</span></div><div class="rpsec"><i style="width:92%"></i><i style="width:60%"></i></div></div></div>`;
}
function calendar(d: MockData): string {
  const rs = rowsOr(d, 6); const days = ["Mon 1", "Tue 2", "Wed 3", "Thu 4", "Fri 5"];
  const ev = [[0, 1, 2], [1, 3, 1.5], [2, 0.5, 1], [3, 2, 2], [4, 1, 1], [2, 3.5, 1.5]];
  return `${bar(d.host)}<div class="mxb cl"><div class="clm"><div class="clmh"><b>December</b><span>2026</span></div><div class="clg">${["M", "T", "W", "T", "F", "S", "S"].map((x) => `<em>${x}</em>`).join("")}${Array.from({ length: 35 }, (_, i) => { const n = i - 0; const day = n >= 0 && n < 31 ? n + 1 : ""; return `<span${day === 4 ? ' class="on"' : [1, 2, 3, 5].includes(day as number) ? ' class="has"' : ""}>${day}</span>`; }).join("")}</div>
<div class="cllg"><p><i style="background:var(--ac)"></i>Meetings</p><p><i style="background:#f59e0b"></i>Deadlines</p><p><i style="background:#10b981"></i>Done</p></div></div>
<div class="clw"><div class="clwh"><b>${d.title}</b><span class="mxchips"><i>Day</i><i class="on">Week</i><i>Month</i></span></div><div class="clgrid"><div class="cltm">${["9 am", "10", "11", "12 pm", "1", "2"].map((t) => `<span>${t}</span>`).join("")}</div>${days.map((dy, di) => `<div class="clday"><p${di === 3 ? ' class="on"' : ""}>${dy}</p><div class="clcol">${ev.map(([x, y, h], ei) => (x === di ? `<div class="clev c${ei % 3}" style="top:${(y! / 6) * 100}%;height:${(h! / 6) * 100}%"><b>${rs[ei]![0]}</b><span>${["9:30", "10:00", "11:30", "1:00", "2:15", "12:30"][ei]}</span></div>` : "")).join("")}</div></div>`).join("")}</div></div></div>`;
}
function map(d: MockData): string {
  const rs = rowsOr(d, 4); const pins = [[118, 92], [236, 64], [318, 132], [176, 168]];
  return `${bar(d.host)}<div class="mxb mp"><div class="mpm"><svg viewBox="0 0 420 230" preserveAspectRatio="xMidYMid slice"><rect width="420" height="230" class="mpsea"/><path class="mpl" d="M30 60l60-30 70 10 40-20 80 18 70-8 50 40-10 60-40 30 10 40-60 20-90-10-50 20-70-20-40-40 10-50z"/><g class="mpr">${[50, 95, 140, 185].map((y) => `<path d="M20 ${y}h380"/>`).join("")}${[70, 150, 230, 310].map((x) => `<path d="M${x} 20v190"/>`).join("")}</g><path class="mprt" d="M118 92C160 70 200 60 236 64S300 100 318 132M118 92C130 130 150 160 176 168"/>${pins.map(([x, y], i) => `<g class="mppin${i === 1 ? " on" : ""}"><circle cx="${x}" cy="${y}" r="14"/><circle cx="${x}" cy="${y}" r="6"/></g>`).join("")}</svg>
<div class="mpchip"><b>${kpisOr(d)[2]?.[0] ?? "98%"}</b><span>${kpisOr(d)[2]?.[1] ?? "On time"}</span></div></div>
<div class="mps"><b>${d.title}</b>${rs.map((r, i) => `<div class="mpsr"><i style="background:${AV[i]}">${i + 1}</i><span><b>${r[0]}</b><em>${r[1] ?? ""}</em></span><span class="flag f-${tone(r[2] ?? "", r[3])}">${r[2] ?? ""}</span></div>`).join("")}</div></div>`;
}
function chat(d: MockData): string {
  const rs = rowsOr(d, 3);
  return `${bar(d.host)}<div class="mxb ch"><div class="chs"><p class="chsh">Threads</p>${["This week", "Needs a look", "Shared with me", "Weekly report"].map((t, i) => `<span${i === 0 ? ' class="on"' : ""}>${t}</span>`).join("")}</div>
<div class="chm"><div class="chq">Which ${d.title.toLowerCase().includes("pipeline") ? "deals" : "items"} need a look this week?</div>
<div class="cha"><span class="mbi">${first(d.brand)}</span><div><p>Three need you before Friday. One is at risk.</p><div class="chtb">${rs.map((r) => `<div><b>${r[0]}</b><em>${r[1] ?? ""}</em><span class="flag f-${tone(r[2] ?? "", r[3])}">${r[2] ?? ""}</span></div>`).join("")}</div><div class="chsg"><i>Assign owners</i><i>Send a nudge</i><i>Export</i></div></div></div>
<div class="chin"><span>Ask anything about your ${d.title.toLowerCase()}…</span><i>↑</i></div></div></div>`;
}
function table(d: MockData): string {
  const rs = rowsOr(d, 5); const val = ["$84,000", "$126,500", "$42,000", "$18,900", "$61,250"]; const pr = [72, 100, 35, 88, 54]; const own = ["Alex P.", "Priya N.", "Lena O.", "Jordan K.", "Dan B."];
  return `${bar(d.host)}<div class="mxb tb"><div class="tbh"><b>${d.title}</b><span class="tbsr">Search…</span><span class="mxchips"><i class="on">Owner</i><i>Status</i><i>Due date</i></span><span class="tbbt">+ New</span></div>
<div class="tbt"><div class="tbr tbhd"><span>Name</span><span>Owner</span><span>Value</span><span>Status</span><span>Progress</span></div>${rs.map((r, i) => `<div class="tbr"><span><b>${r[0]}</b></span><span class="tbo"><i style="background:${AV[i]}">${own[i]![0]}</i>${own[i]}</span><span>${val[i]}</span><span><span class="flag f-${tone(r[2] ?? "", r[3])}">${r[2] ?? ""}</span></span><span class="tbp"><i style="width:${pr[i]}%"></i></span></div>`).join("")}</div></div>`;
}
/** A product picture of this kind (not "dashboard", which lib/lp-render.ts draws itself). */
export function mockHtml(k: MockKind, d: MockData, dark = false): string {
  const inner = { analytics, pipeline, mobile, report, calendar, map, chat, table, dashboard: analytics }[k](d);
  const framed = k !== "mobile" && k !== "report";
  return `<div class="mx mk-${k}${framed ? " mxf" : ""}${dark ? " dk" : ""}" aria-hidden="true">${inner}</div>`;
}

/** CSS for the product pictures a page uses (or every one, for the editor). */
export function mockCss(kinds: Iterable<string> | "all", head: string): string {
  const want = kinds === "all" ? new Set<string>(MOCKS) : new Set(kinds);
  if (![...want].some((k) => k !== "dashboard")) return "";
  const H = `'${head}',Inter,sans-serif`;
  const base = `.lp .mx{--mb:#fff;--mf:#12121a;--ms:#6e6e82;--ml:#ececf2;--mt:#f6f6fa;color:var(--mf);font-size:12px;text-align:left;line-height:1.35}.lp .mx.dk{--mb:#13141f;--mf:#ececf3;--ms:#9a9bb2;--ml:#272838;--mt:#1a1b28}
.lp .mxf{background:var(--mb);border-radius:16px;overflow:hidden;box-shadow:0 50px 100px -20px rgb(20 20 50/.28),0 0 0 1px rgb(0 0 0/.06)}.lp .mx.dk.mxf{box-shadow:0 0 0 1px rgb(255 255 255/.1),0 50px 100px -10px rgb(0 0 0/.6)}
.lp .mxbar{display:flex;align-items:center;gap:12px;padding:10px 14px;background:var(--mt);border-bottom:1px solid var(--ml)}.lp .mxd i{width:9px;height:9px;border-radius:50%;display:inline-block;margin-right:5px;background:#ff6159}.lp .mxd i:nth-child(2){background:#ffbd2e}.lp .mxd i:nth-child(3){background:#28c941}
.lp .mxu{flex:1;max-width:260px;margin:0 auto;background:var(--mb);border-radius:7px;padding:3px 10px;color:var(--ms);font-size:11px;text-align:center;box-shadow:inset 0 0 0 1px var(--ml)}
.lp .mxb{padding:16px;min-width:0}.lp .mx b{font-weight:700}.lp .mx em{font-style:normal}.lp .mxchips{display:flex;gap:4px}.lp .mxchips i{font-style:normal;font-size:10px;padding:3px 8px;border-radius:999px;background:var(--mt);color:var(--ms);white-space:nowrap}.lp .mxchips i.on{background:var(--acs);color:var(--act)}.lp .mx.dk .mxchips i.on{background:rgb(255 255 255/.1);color:#fff}
.lp .mx .flag{font-size:10px;padding:2px 7px}.lp .mbi{width:26px;height:26px;border-radius:8px;background:var(--ac);color:var(--on);display:inline-grid;place-items:center;font-weight:800;font-size:12px;flex:none}`;
  const C: Record<string, string> = {
    analytics: `.lp .an{display:grid;grid-template-columns:minmax(0,1.7fr) minmax(0,1fr);gap:14px}.lp .anm,.lp .ans>div{border:1px solid var(--ml);border-radius:12px;padding:12px}.lp .anh{display:flex;justify-content:space-between;align-items:center;color:var(--ms);font-weight:600}
.lp .anv{display:flex;align-items:baseline;gap:8px;margin:8px 0 4px;flex-wrap:wrap}.lp .anv b{font-family:${H};font-size:28px;letter-spacing:-.03em}.lp .anv em{color:#13795b;background:#e7f5ee;border-radius:999px;padding:1px 7px;font-size:11px;font-weight:700}.lp .anv span{color:var(--ms);font-size:11px;width:100%}
.lp .anc{width:100%;height:118px;display:block}.lp .anc line{stroke:var(--ml)}.lp .anc rect{fill:var(--ac);opacity:.22}.lp .anc rect.on{opacity:1}.lp .anc polyline{fill:none;stroke:var(--ac);stroke-width:2.5;vector-effect:non-scaling-stroke}.lp .anx{display:flex;justify-content:space-between;color:var(--ms);font-size:10px;padding-top:4px}
.lp .ans{display:grid;gap:10px;align-content:start}.lp .andn{display:grid;grid-template-columns:76px 1fr;gap:4px 10px;align-items:center}.lp .andn>span{grid-row:span 3;width:76px;height:76px;border-radius:50%;display:grid;place-items:center;position:relative}.lp .andn>span:after{content:"";position:absolute;inset:13px;border-radius:50%;background:var(--mb)}.lp .andn>span b{position:relative;z-index:1;font-size:15px}
.lp .andn p{margin:0;display:flex;align-items:center;gap:6px;color:var(--ms);font-size:11px}.lp .andn p i{width:8px;height:8px;border-radius:2px}.lp .andn p em{margin-left:auto;color:var(--mf);font-weight:700}.lp .ant{display:grid;grid-template-columns:1fr 80px;align-items:end}.lp .ant span{color:var(--ms);font-size:11px;grid-column:1/-1}.lp .ant b{font-family:${H};font-size:19px}.lp .ant svg{width:80px;height:22px}.lp .ant polyline{fill:none;stroke:var(--ac);stroke-width:2}`,
    pipeline: `.lp .plh{display:flex;align-items:center;gap:10px;margin-bottom:12px}.lp .plh b{font-size:15px;margin-right:auto}.lp .avs2{display:flex}.lp .avs2 i,.lp .plf i,.lp .mpsr>i,.lp .tbo i{width:22px;height:22px;border-radius:50%;color:#fff;font-style:normal;font-size:10px;font-weight:700;display:grid;place-items:center;flex:none}.lp .avs2 i{margin-left:-6px;box-shadow:0 0 0 2px var(--mb)}
.lp .plc{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}.lp .plk{background:var(--mt);border-radius:12px;padding:8px;display:grid;gap:8px;align-content:start}.lp .plkh{display:flex;align-items:center;gap:6px;font-weight:700;font-size:11px;color:var(--ms);padding:2px 4px}.lp .plkh i{width:8px;height:8px;border-radius:50%;background:#f59e0b}.lp .plkh i.t1{background:#ef4444}.lp .plkh i.t2{background:#10b981}.lp .plkh em{margin-left:auto;background:var(--mb);border-radius:999px;padding:0 7px}
.lp .plcard{background:var(--mb);border-radius:10px;padding:10px;display:grid;gap:4px;box-shadow:0 1px 2px rgb(0 0 0/.06),0 0 0 1px var(--ml)}.lp .plcard>b{font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .plcard>span{color:var(--ms);font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .plf{display:flex;align-items:center;gap:6px;margin-top:4px}.lp .plf strong{font-size:12px;margin-right:auto}`,
    mobile: `.lp .mbw{position:relative;display:flex;justify-content:center;padding:10px 0 20px}.lp .mbp{width:270px;border-radius:44px;background:#0b0b10;padding:10px;box-shadow:0 50px 90px -20px rgb(20 20 50/.45),0 0 0 1px rgb(0 0 0/.2)}.lp .mbs{background:var(--mt);border-radius:35px;overflow:hidden;padding:12px 14px 0;display:grid;gap:10px}
.lp .mbst{display:flex;justify-content:space-between;font-size:11px;font-weight:700;padding:0 6px}.lp .mbsi{display:flex;gap:3px;align-items:flex-end}.lp .mbsi i{width:3px;background:var(--mf);border-radius:1px}.lp .mbsi i:nth-child(1){height:5px}.lp .mbsi i:nth-child(2){height:7px}.lp .mbsi i:nth-child(3){height:9px}
.lp .mbhd{display:flex;justify-content:space-between;align-items:center}.lp .mbhd span{display:grid}.lp .mbhd em{color:var(--ms);font-size:11px}.lp .mbhd b{font-size:16px;font-family:${H};letter-spacing:-.02em}
.lp .mbk{border-radius:18px;padding:14px;background:linear-gradient(140deg,var(--ac),var(--ac2));color:var(--on);display:grid;gap:2px}.lp .mbk span{font-size:11px;opacity:.85}.lp .mbk b{font-family:${H};font-size:28px;letter-spacing:-.03em}.lp .mbk svg{width:100%;height:34px}.lp .mbk polyline{fill:none;stroke:currentColor;stroke-width:2.2;opacity:.9}
.lp .mbq{display:grid;grid-template-columns:1fr 1fr;gap:8px}.lp .mbq div{background:var(--mb);border-radius:14px;padding:10px;display:grid}.lp .mbq b{font-size:17px;font-family:${H}}.lp .mbq span{font-size:10px;color:var(--ms)}
.lp .mbl{background:var(--mb);border-radius:16px;padding:8px 10px;display:grid;gap:2px}.lp .mblh{margin:2px 0 4px;font-weight:700;font-size:11px;color:var(--ms)}.lp .mbr{display:grid;grid-template-columns:24px minmax(0,1fr) auto;gap:8px;align-items:center;padding:6px 0;border-top:1px solid var(--ml)}.lp .mbr:nth-child(2){border-top:0}.lp .mbr>i{width:24px;height:24px;border-radius:8px;color:#fff;font-style:normal;font-weight:700;font-size:10px;display:grid;place-items:center}.lp .mbr>span:not(.flag){display:grid;min-width:0}.lp .mbr b{font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .mbr em{font-size:10px;color:var(--ms);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.lp .mbtab{display:flex;justify-content:space-around;background:var(--mb);margin:0 -14px;padding:8px 0 14px;border-top:1px solid var(--ml)}.lp .mbtab span{display:grid;justify-items:center;gap:3px;font-size:9px;color:var(--ms)}.lp .mbtab i{width:16px;height:16px;border-radius:5px;background:var(--ml)}.lp .mbtab .on{color:var(--act)}.lp .mx.dk .mbtab .on{color:#fff}.lp .mbtab .on i{background:var(--ac)}
.lp .mbn{position:absolute;left:calc(50% - 330px);top:22%;width:250px;background:#fff;color:#12121a;border-radius:16px;padding:12px;display:flex;gap:10px;align-items:center;box-shadow:0 24px 50px rgb(20 20 50/.2),0 0 0 1px rgb(0 0 0/.04);font-size:12px}.lp .mbn>span:last-child{display:grid;color:#55556a}.lp .mbn>span b{color:#12121a}.lp .mbn2{left:auto;right:calc(50% - 300px);top:auto;bottom:18%;width:auto;display:grid;gap:0}.lp .mbn2 b{font-family:${H};font-size:24px;color:var(--act)}`,
    report: `.lp .rpw{position:relative;padding:18px 26px 26px}.lp .rpb{position:absolute;inset:26px 40px 10px 40px;background:#fff;border-radius:6px;box-shadow:0 10px 30px rgb(20 20 50/.12);transform:rotate(3deg)}.lp .rpb2{transform:rotate(-4deg);inset:30px 30px 14px 50px;background:#f4f4f8}
.lp .rpp{position:relative;background:#fff;color:#12121a;border-radius:6px;padding:26px 28px;display:grid;gap:16px;box-shadow:0 40px 80px -20px rgb(20 20 50/.35),0 0 0 1px rgb(0 0 0/.05)}.lp .rph{display:flex;gap:10px;align-items:center;border-bottom:2px solid #12121a;padding-bottom:12px}.lp .rph>span:nth-child(2){display:grid}.lp .rph b{font-family:${H};font-size:17px;letter-spacing:-.02em}.lp .rph em{color:#6e6e82;font-size:11px}.lp .rpg{margin-left:auto;font-size:9px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;color:var(--act);border:1px solid currentColor;border-radius:4px;padding:2px 6px}
.lp .rpsec{display:grid;gap:7px}.lp .rpsec>i{height:7px;border-radius:4px;background:#e9e9f0;display:block}.lp .rpl{margin:0;font-size:10px;font-weight:800;letter-spacing:.08em;text-transform:uppercase;color:#6e6e82}.lp .rpkp{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}.lp .rpkp div{border-left:3px solid var(--ac);padding:2px 0 2px 10px;display:grid}.lp .rpkp b{font-family:${H};font-size:22px;letter-spacing:-.02em}.lp .rpkp span{font-size:10px;color:#6e6e82}
.lp .rpbar{display:grid;grid-template-columns:minmax(0,130px) 1fr 34px;gap:10px;align-items:center;font-size:11px}.lp .rpbar>span:first-child{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .rpt{height:10px;background:#f1f1f6;border-radius:5px;overflow:hidden}.lp .rpt i{display:block;height:100%;background:var(--ac);border-radius:5px}.lp .rpbar em{color:#6e6e82;text-align:right}
.lp .rpcall{background:var(--acs);border-radius:8px;padding:10px 12px;display:grid;gap:2px;font-size:12px}.lp .rpcall b{color:var(--act);font-size:10px;letter-spacing:.08em;text-transform:uppercase}`,
    calendar: `.lp .cl{display:grid;grid-template-columns:170px minmax(0,1fr);gap:14px}.lp .clm{display:grid;gap:10px;align-content:start}.lp .clmh{display:flex;justify-content:space-between;font-size:13px}.lp .clmh span{color:var(--ms)}.lp .clg{display:grid;grid-template-columns:repeat(7,1fr);gap:2px;text-align:center;font-size:10px}.lp .clg em{color:var(--ms);font-weight:700}.lp .clg span{padding:4px 0;border-radius:6px}.lp .clg span.has{box-shadow:inset 0 -2px 0 var(--ac)}.lp .clg span.on{background:var(--ac);color:var(--on);font-weight:700}
.lp .cllg p{margin:4px 0;display:flex;gap:6px;align-items:center;font-size:11px;color:var(--ms)}.lp .cllg i{width:8px;height:8px;border-radius:3px}.lp .clw{border-left:1px solid var(--ml);padding-left:14px;min-width:0}.lp .clwh{display:flex;justify-content:space-between;align-items:center;margin-bottom:8px}.lp .clwh b{font-size:14px}
.lp .clgrid{display:grid;grid-template-columns:34px repeat(5,minmax(0,1fr));gap:6px}.lp .cltm{display:grid;grid-template-rows:20px repeat(6,1fr);font-size:9px;color:var(--ms)}.lp .cltm span:first-child{grid-row:2}.lp .clday p{margin:0 0 6px;height:14px;font-size:10px;font-weight:700;color:var(--ms);text-align:center}.lp .clday p.on{color:var(--act)}.lp .clcol{position:relative;height:200px;background:repeating-linear-gradient(var(--mb) 0 32px,var(--ml) 32px 33px);border-radius:6px}
.lp .clev{position:absolute;left:2px;right:2px;border-radius:7px;padding:5px 6px;display:grid;align-content:start;gap:1px;overflow:hidden;font-size:10px;background:var(--acs);box-shadow:inset 3px 0 0 var(--ac);color:var(--act)}.lp .clev b{font-size:10px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--mf)}.lp .clev.c1{background:#fff4d6;box-shadow:inset 3px 0 0 #f59e0b;color:#9a6400}.lp .clev.c2{background:#e7f5ee;box-shadow:inset 3px 0 0 #10b981;color:#13795b}.lp .mx.dk .clev b{color:#12121a}`,
    map: `.lp .mp{display:grid;grid-template-columns:minmax(0,1.5fr) minmax(0,1fr);gap:14px}.lp .mpm{position:relative;border-radius:12px;overflow:hidden;min-height:230px}.lp .mpm svg{position:absolute;inset:0;width:100%;height:100%}.lp .mpsea{fill:var(--mt)}.lp .mpl{fill:var(--acs);stroke:var(--ac);stroke-opacity:.35}.lp .mx.dk .mpl{fill:rgb(255 255 255/.07);stroke:rgb(255 255 255/.2)}.lp .mx.dk .mppin circle:last-child{stroke:#13141f}.lp .mpr path{stroke:var(--ml);stroke-width:1}.lp .mprt{fill:none;stroke:var(--ac);stroke-width:2.5;stroke-dasharray:6 5}
.lp .mppin circle:first-child{fill:var(--ac);opacity:.18}.lp .mppin circle:last-child{fill:var(--ac);stroke:#fff;stroke-width:2.5}.lp .mppin.on circle:first-child{opacity:.32}.lp .mpchip{position:absolute;left:12px;bottom:12px;background:var(--mb);border-radius:10px;padding:8px 12px;display:grid;box-shadow:0 10px 24px rgb(0 0 0/.12)}.lp .mpchip b{font-family:${H};font-size:20px;color:var(--act)}.lp .mx.dk .mpchip b{color:#fff}.lp .mpchip span{font-size:10px;color:var(--ms)}
.lp .mps{display:grid;gap:6px;align-content:start}.lp .mps>b{font-size:14px;margin-bottom:4px}.lp .mpsr{display:grid;grid-template-columns:22px minmax(0,1fr) auto;gap:8px;align-items:center;border:1px solid var(--ml);border-radius:10px;padding:8px}.lp .mpsr>span:not(.flag){display:grid;min-width:0}.lp .mpsr b{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .mpsr em{color:var(--ms);font-size:10px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}`,
    chat: `.lp .ch{display:grid;grid-template-columns:150px minmax(0,1fr);gap:0;padding:0}.lp .chs{border-right:1px solid var(--ml);padding:14px 10px;display:grid;gap:4px;align-content:start;background:var(--mt)}.lp .chsh{margin:0 0 6px 6px;font-weight:700;color:var(--ms);font-size:11px}.lp .chs span{padding:7px 8px;border-radius:8px;color:var(--ms);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .chs span.on{background:var(--mb);color:var(--mf);font-weight:600;box-shadow:0 0 0 1px var(--ml)}
.lp .chm{padding:16px;display:grid;gap:14px;align-content:start;min-width:0}.lp .chq{justify-self:end;max-width:75%;background:var(--ac);color:var(--on);border-radius:16px 16px 4px 16px;padding:10px 14px;font-size:13px}.lp .cha{display:grid;grid-template-columns:26px minmax(0,1fr);gap:10px}.lp .cha p{margin:0 0 8px;font-size:13px}
.lp .chtb{border:1px solid var(--ml);border-radius:10px;overflow:hidden}.lp .chtb div{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr) auto;gap:8px;align-items:center;padding:7px 10px;border-top:1px solid var(--ml)}.lp .chtb div:first-child{border-top:0}.lp .chtb b,.lp .chtb em{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .chtb em{color:var(--ms);font-size:11px}
.lp .chsg{display:flex;gap:6px;flex-wrap:wrap;margin-top:8px}.lp .chsg i{font-style:normal;font-size:11px;border:1px solid var(--ml);border-radius:999px;padding:4px 10px;color:var(--act)}.lp .mx.dk .chsg i{color:#fff}.lp .chin{display:flex;align-items:center;gap:8px;border:1px solid var(--ml);border-radius:12px;padding:8px 8px 8px 12px;color:var(--ms)}.lp .chin span{flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .chin i{font-style:normal;width:26px;height:26px;border-radius:8px;background:var(--ac);color:var(--on);display:grid;place-items:center;font-weight:800}`,
    table: `.lp .tbh{display:flex;align-items:center;gap:10px;margin-bottom:12px}.lp .tbh>b{font-size:15px}.lp .tbsr{flex:1;max-width:200px;border:1px solid var(--ml);border-radius:8px;padding:5px 10px;color:var(--ms)}.lp .tbbt{margin-left:auto;background:var(--ac);color:var(--on);border-radius:8px;padding:5px 10px;font-weight:700;white-space:nowrap}
.lp .tbt{border:1px solid var(--ml);border-radius:12px;overflow:hidden}.lp .tbr{display:grid;grid-template-columns:minmax(0,1.6fr) minmax(0,1fr) minmax(0,.8fr) minmax(0,.8fr) minmax(0,.9fr);gap:10px;align-items:center;padding:9px 12px;border-top:1px solid var(--ml)}.lp .tbr>span{min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .tbhd{border-top:0;background:var(--mt);color:var(--ms);font-size:10px;font-weight:700;text-transform:uppercase;letter-spacing:.06em}
.lp .tbo{display:flex!important;gap:6px;align-items:center}.lp .tbp{height:6px;background:var(--mt);border-radius:3px;overflow:hidden}.lp .tbp i{display:block;height:100%;background:var(--ac);border-radius:3px}`,
  };
  const phone = `.lp .an,.lp .mp,.lp .cl,.lp .ch{grid-template-columns:minmax(0,1fr)}.lp .ans{grid-template-columns:1fr 1fr}.lp .andn{grid-column:1/-1}.lp .clm,.lp .chs,.lp .mps{display:none}.lp .clw{border:0;padding:0}.lp .plc{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .plk:nth-child(3){display:none}.lp .mbn{display:none}.lp .mbp{width:240px}
.lp .tbr{grid-template-columns:minmax(0,1.4fr) minmax(0,.9fr) minmax(0,.8fr)}.lp .tbr>span:nth-child(2),.lp .tbr>span:nth-child(5){display:none}.lp .tbh .mxchips,.lp .tbsr{display:none}.lp .rpw{padding:10px 8px 16px}.lp .rpb{display:none}.lp .rpp{padding:18px}.lp .rpbar{grid-template-columns:minmax(0,90px) 1fr 30px}.lp .mxchips i:nth-child(n+3){display:none}.lp .plh .mxchips{display:none}`;
  const tab = `.lp .mbn{left:0}.lp .mbn2{right:0}`;
  return `${base}\n${[...want].map((k) => C[k] ?? "").join("\n")}\n@container lp (min-width:721px) and (max-width:1000px){${tab}}\n@container lp (max-width:720px){${phone}}`;
}

// ---- page looks and section backgrounds --------------------------------------------------------------------------------
export const LOOKS = ["classic", "warm", "slate", "soft", "paper", "dark"] as const;
export const lookOf = (v: string | undefined) => { const k = String(v ?? "").trim().toLowerCase(); return (LOOKS as readonly string[]).includes(k) && k !== "classic" ? k : ""; };
export const BGS = ["white", "soft", "tint", "dark"] as const;
export const bgOf = (v: string | undefined) => { const k = String(v ?? "").trim().toLowerCase(); return (BGS as readonly string[]).includes(k) && k !== "white" ? k : ""; };
/** The serif a look pairs with the brand's own fonts (loaded with them), or "". */
export const serifOf = (look: string) => (look === "warm" || look === "dark" ? "Instrument Serif" : look === "paper" ? "Fraunces" : "");

/** CSS for the looks and backgrounds a page uses ("look:warm", "bg:dark"…, or "all"). `t` = tint(), `acd` = the accent
 *  readable on dark, `act` = readable on white. */
export function lookCss(keys: Iterable<string> | "all", accent: string, head: string, t: (c: string, k: number, to?: string) => string, acd: string): string {
  const all = keys === "all"; const ks = all ? new Set<string>() : new Set(keys);
  const has = (k: string) => all || ks.has(k);
  const IS = `'Instrument Serif',Georgia,serif`, FR = `'Fraunces',Georgia,serif`;
  const out: string[] = [];
  const darkRules = (P: string, bg: string) => `${P}{background:${bg};color:#ececf3;--acd:${acd}}
${P} h1,${P} h2,${P} h3,${P} .brand,${P} summary,${P} .qc figcaption b,${P} .stepc b,${P} .fbt{color:#fff}
${P} .secSub,${P} .heroSub,${P} .card p,${P} .bt p,${P} .ib p,${P} .vc p,${P} .sline p,${P} .tl p,${P} .mc p,${P} details p,${P} .fgrid p,${P} .muted,${P} .qc figcaption,${P} .prep,${P} .casep .body,${P} .two .body,${P} .spk span,${P} .arow p,${P} .ck2 .tk li,${P} .pc .pp span,${P} .pnote{color:#a6a8bb}
${P} .card,${P} .bt,${P} .qc,${P} .mc,${P} .pc,${P} .vs .old,${P} .lgrid .wm,${P} .hwall .wm,${P} .ib,${P} .vc,${P} .spk,${P} .casep,${P} .stepc,${P} .qcard,${P} .hstats{background:rgb(255 255 255/.045);border-color:rgb(255 255 255/.1);color:#ececf3;box-shadow:none}
${P} .vs .new,${P} .pc.hot{background:rgb(255 255 255/.07)}${P} .hlt .us{background:rgb(255 255 255/.05)}${P} .qc blockquote,${P} .qcard p{color:#e6e7f0}
${P} .lbl,${P} .eyebrow,${P} h1 .hl,${P} h2 em,${P} .card .num,${P} .big,${P} td.us,${P} .hlt td.us,${P} .srow b,${P} .three b,${P} .ib .ibi,${P} .vc .ibi{color:var(--acd)}
${P} .card .num,${P} .ib .ibi,${P} .vc .ibi{background:rgb(255 255 255/.07)}${P} .tk li{color:#d8d9e4}${P} .tk li:before,${P} .ibl li:before{background:rgb(255 255 255/.09);color:var(--acd)}
${P} details,${P} td,${P} th,${P} .ngrid>div{border-color:rgb(255 255 255/.1)}${P} th{color:#a6a8bb}${P} .wm,${P} .mq .wm,${P} .logos .t{color:#a3a5b8}${P} .logos{border-color:rgb(255 255 255/.08)}
${P} .cta2{background:transparent;border-color:rgb(255 255 255/.28);color:#fff}${P} .soft{background:rgb(255 255 255/.02)}
${P} .formsec:not(.L-band) .form,${P} .cf .form,${P} .assetp .form{background:rgb(255 255 255/.05)}${P} .formsec:not(.L-band) .form label,${P} .cf .form label,${P} .assetp .form label,${P} .formsec:not(.L-band) .form .nt{color:#b9bacb}${P} .formsec:not(.L-band) .form input,${P} .formsec:not(.L-band) .form select,${P} .cf .form input,${P} .assetp .form input{background:#16171f;border-color:#30313f;color:#fff}
${P} .mck{background:#171823;box-shadow:0 0 0 1px rgb(255 255 255/.08);color:#ececf3}${P} .mck .mkh span,${P} .mck .mkt,${P} .mva span,${P} .mck .mkv{color:#a6a8bb}${P} .ring>span:after{background:#171823}${P} .mvt i{background:#2b2c3a}
${P} .sline .dot{box-shadow:0 0 0 8px ${bg},0 0 0 9px rgb(255 255 255/.15)}${P} .tl li:before{background:${bg}}${P} .assetp{border-color:rgb(255 255 255/.12)}
${P} .ibl li{color:#c4c5d6}${P} .vs .new .vh,${P} .cqn>b,${P} .ngrid b,${P} .hstats b{color:var(--acd)}${P} .vs .old .vh{color:#a6a8bb}${P} .mvb{background:#20212d;color:#a6a8bb}${P} .mvb b{color:#fff}${P} .mvt,${P} .mkr{border-color:rgb(255 255 255/.08)}${P} .mva i{box-shadow:0 0 0 3px #171823}${P}.formsec.L-band,${P} .formsec.L-band{background:radial-gradient(60% 80% at 50% 0%,${t(accent, .4, "#0a0a0f")},#0a0a0f)}
${P} .hlt th.us span{color:var(--on)}${P} .qsplit .by span,${P} .qline{color:#a6a8bb}`;
  if (has("look:dark") || has("bg:dark")) {
    if (has("look:dark")) out.push(darkRules(".lp.k-dark", "#0a0a0f"), `.lp.k-dark .nav,.lp.k-dark .fsimple{background:#0a0a0f;border-color:rgb(255 255 255/.08);color:#a6a8bb}.lp.k-dark .navcta{background:#fff;color:#0a0a0f!important}.lp.k-dark .fsimple a,.lp.k-dark .fsimple .flegal,.lp.k-dark .fsimple .flegal span{color:#b4b6c8;border-color:rgb(255 255 255/.1)}.lp.k-dark .pills{background:rgb(255 255 255/.06)}.lp.k-dark .pills a{color:#b9bacb}.lp.k-dark .pills a:first-child{background:rgb(255 255 255/.1);color:#fff}
.lp.k-dark .heroBg{background:radial-gradient(70% 60% at 75% 0%,${t(accent, .45, "#0a0a0f")}66,transparent 70%),radial-gradient(50% 50% at 0% 100%,${t(accent, .3, "#0a0a0f")}55,transparent 70%),#0a0a0f}
.lp.k-dark h1 .hl,.lp.k-dark h2 em{font-family:${IS};font-style:italic;font-weight:400;letter-spacing:-.01em}.lp.k-dark .hd h2,.lp.k-dark h1{letter-spacing:-.035em}.lp.k-dark .foot{background:linear-gradient(120deg,var(--ac2),var(--ac))}
.lp.k-dark .nband,.lp.k-dark .csplit,.lp.k-dark .ftr:not(.fsimple){background:#111219}.lp.k-dark .hctr .eyebrow{background:rgb(255 255 255/.06);border-color:rgb(255 255 255/.14)}.lp.k-dark .pchip,.lp.k-dark .fc{color:#12121a}`);
    if (has("bg:dark")) out.push(darkRules(".lp .bg-dark", "#0e0f17"));
  }
  if (has("bg:soft")) out.push(`.lp .bg-soft{background:#f6f7f9}.lp.k-warm .bg-soft{background:#f5eee3}.lp.k-dark .bg-soft{background:#111219}`);
  if (has("bg:tint")) out.push(`.lp .bg-tint{background:${t(accent, .07)}}.lp .bg-tint .card,.lp .bg-tint .bt,.lp .bg-tint .qc,.lp .bg-tint .ib,.lp .bg-tint .vc{border-color:transparent;box-shadow:0 1px 2px rgb(20 20 40/.05)}`);
  if (has("look:warm")) out.push(`.lp.k-warm{background:#fcfaf6;color:#1f1a16}.lp.k-warm .nav,.lp.k-warm .fsimple{background:#fcfaf6;border-color:#ede5d8}.lp.k-warm .soft{background:#f6f0e6}.lp.k-warm .logos{border-color:#ede5d8}
.lp.k-warm .heroBg{background:radial-gradient(60% 70% at 90% 10%,${t(accent, .14)},transparent 70%),linear-gradient(180deg,#f7f0e4,#fcfaf6)}.lp.k-warm h1 .hl,.lp.k-warm h2 em,.lp.k-warm .qsplit blockquote,.lp.k-warm .qbig blockquote{font-family:${IS};font-style:italic;font-weight:400;letter-spacing:-.01em}.lp.k-warm h1 .hl{font-size:1.08em}
.lp.k-warm .heroSub,.lp.k-warm .secSub,.lp.k-warm .card p,.lp.k-warm .bt p,.lp.k-warm .ib p,.lp.k-warm .vc p,.lp.k-warm details p{color:#5b5048}.lp.k-warm .card,.lp.k-warm .bt,.lp.k-warm .qc,.lp.k-warm .mc,.lp.k-warm .pc,.lp.k-warm .ib,.lp.k-warm .vc,.lp.k-warm .spk{background:#fffdf9;border-color:#ece3d4}
.lp.k-warm details,.lp.k-warm td,.lp.k-warm th{border-color:#ece3d4}.lp.k-warm .nband,.lp.k-warm .csplit,.lp.k-warm .ftr:not(.fsimple){background:#1d1814}.lp.k-warm .cta1,.lp.k-warm .cta2,.lp.k-warm .navcta{border-radius:999px}.lp.k-warm .navcta{background:#1d1814}.lp.k-warm .cta2{background:transparent;border-color:#d8ccb9}.lp.k-warm .hctr .eyebrow{border-color:#e6dccb}`);
  if (has("look:slate")) out.push(`.lp.k-slate{color:#0f172a}.lp.k-slate .soft{background:#f1f4f8}.lp.k-slate .heroBg{background:linear-gradient(180deg,rgb(255 255 255/0),#fff 92%),linear-gradient(#e7ecf2 1px,transparent 1px) 0 0/44px 44px,linear-gradient(90deg,#e7ecf2 1px,transparent 1px) 0 0/44px 44px,#f8fafc}
.lp.k-slate .card,.lp.k-slate .bt,.lp.k-slate .qc,.lp.k-slate .mc,.lp.k-slate .pc,.lp.k-slate .ib,.lp.k-slate .vc,.lp.k-slate .spk,.lp.k-slate .hform,.lp.k-slate .fcard,.lp.k-slate .mck,.lp.k-slate .ccard,.lp.k-slate .casep,.lp.k-slate .qcard{border-radius:8px}.lp.k-slate .cta1,.lp.k-slate .cta2,.lp.k-slate .navcta{border-radius:6px}
.lp.k-slate .heroSub,.lp.k-slate .secSub,.lp.k-slate .card p,.lp.k-slate .bt p,.lp.k-slate .ib p,.lp.k-slate .vc p{color:#475569}.lp.k-slate .card,.lp.k-slate .bt,.lp.k-slate .qc,.lp.k-slate .ib,.lp.k-slate .vc,.lp.k-slate .mc,.lp.k-slate .pc{border-color:#e2e8f0}
.lp.k-slate .nband,.lp.k-slate .csplit,.lp.k-slate .ftr:not(.fsimple),.lp.k-slate .navcta{background:#0f172a}.lp.k-slate .lbl,.lp.k-slate .eyebrow{letter-spacing:.14em}.lp.k-slate .hctr .eyebrow{border-radius:6px}.lp.k-slate .hd h2,.lp.k-slate h1{letter-spacing:-.04em}`);
  if (has("look:soft")) out.push(`.lp.k-soft .soft{background:${t(accent, .05)}}.lp.k-soft .heroBg{background:radial-gradient(40% 50% at 15% 20%,${t(accent, .16)},transparent 70%),radial-gradient(40% 50% at 85% 10%,#fde7f3,transparent 70%),radial-gradient(50% 40% at 60% 90%,#e0f2fe,transparent 70%),#fff}
.lp.k-soft .card,.lp.k-soft .bt,.lp.k-soft .qc,.lp.k-soft .mc,.lp.k-soft .pc,.lp.k-soft .ib,.lp.k-soft .vc,.lp.k-soft .spk,.lp.k-soft .ccard{border-radius:26px}.lp.k-soft .cta1,.lp.k-soft .cta2,.lp.k-soft .navcta{border-radius:999px}.lp.k-soft .ib,.lp.k-soft .vc,.lp.k-soft .bt,.lp.k-soft .qc{background:${t(accent, .035)};border-color:${t(accent, .1)}}
.lp.k-soft .nband,.lp.k-soft .csplit,.lp.k-soft .ftr:not(.fsimple){background:${t(accent, .22, "#0b0b1a")}}.lp.k-soft .navcta{background:var(--ac);color:var(--on)!important}`);
  if (has("look:paper")) out.push(`.lp.k-paper{color:#111}.lp.k-paper h1,.lp.k-paper h2,.lp.k-paper .qsplit blockquote,.lp.k-paper .qbig blockquote,.lp.k-paper .cq blockquote{font-family:${FR};font-weight:600;letter-spacing:-.025em}.lp.k-paper h1 .hl{font-style:italic;font-weight:500}
.lp.k-paper .heroBg{background:#f5f3ee}.lp.k-paper .soft{background:#f5f3ee}.lp.k-paper .card,.lp.k-paper .bt,.lp.k-paper .qc,.lp.k-paper .mc,.lp.k-paper .pc,.lp.k-paper .ib,.lp.k-paper .vc,.lp.k-paper .spk,.lp.k-paper .mck{border-radius:4px;box-shadow:none;border-color:#dedad0}.lp.k-paper .cta1,.lp.k-paper .cta2,.lp.k-paper .navcta{border-radius:4px}
.lp.k-paper .lbl,.lp.k-paper .eyebrow{display:flex;align-items:center;gap:10px}.lp.k-paper .lbl:after,.lp.k-paper .eyebrow:after{content:"";height:1px;width:40px;background:currentColor;opacity:.5}.lp.k-paper .hctr .eyebrow:after,.lp.k-paper .hd.ctr .lbl:after{display:none}
.lp.k-paper .nband,.lp.k-paper .csplit,.lp.k-paper .ftr:not(.fsimple),.lp.k-paper .navcta{background:#111}.lp.k-paper .heroSub,.lp.k-paper .secSub{color:#4a4a4a}.lp.k-paper .hd h2{font-size:44px}`);
  // Bands that carry their own color keep their own text colors under any look.
  if (out.length) out.push(`.lp[class*=" k-"] .ccard .secSub,.lp[class*=" k-"] .nacc .ngrid span{color:var(--on)}.lp[class*=" k-"] .csplit .secSub,.lp[class*=" k-"] .prdk .secSub,.lp[class*=" k-"] .prdk .pnote{color:#a9aac0}.lp[class*=" k-"] .hdark .heroSub{color:#b8b9cc}.lp[class*=" k-"] .hbook .heroSub{color:#c3c4d6}.lp:not(.k-dark)[class*=" k-"] .prdk .pc:not(.hot){background:#161726;border-color:#262738;color:#e8e8f0}`);
  return out.join("\n") + (out.length ? `\n@container lp (max-width:720px){.lp.k-paper .hd h2{font-size:28px}}` : "");
}
