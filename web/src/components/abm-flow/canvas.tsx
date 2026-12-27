"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// ABM › Plays › Editor: the play as blocks on a canvas. Drag blocks from the library (or click one to add it after the
// selected block), drag a block to move it, drag from a block's right edge to another block to connect them, click a
// connection to remove it. If blocks have a yes and a no path. A draft until published.
import Link from "next/link";
import { useRouter } from "next/navigation";
import { useCallback, useEffect, useRef, useState } from "react";
import { Empty } from "@/components/ui";
import { Modal } from "@/components/shell";
import { STAGES, STAGE_LABEL, type Account, type Stage } from "@/lib/abm-flow";
import { PLAY_TEMPLATES, ROLE_LIST, TRIGGERS, COL_GAP, ROW_GAP, COND, NODE_H, meets, NODE_W, SCHEDULES_G, SIGNALS, UNTIL, condText, flowThrough, inPlay, newId, nextStageLabel, problems, runsFor, tidy, type CondKey, type GEdge, type GKind, type GNode, type Graph } from "@/lib/abm-graph";
import { TPL, flow, useAbmFlow } from "@/lib/abm-flow-store";
import { testBlock, type RunStep } from "@/lib/abm-run";
import { MailBlockFields, useNoMail } from "./mail";
import { Logo } from "./ui";
import { usePlaysWho } from "@/components/plays-team";
import { cents } from "@/lib/money";
import { useUndo } from "@/components/agent-ui/kit/a11y";
import { Toaster } from "@/components/agent-ui/base/toast/toast";
import { Status } from "@/components/agent-frame/ui";

const KIND: Record<GKind, { label: string; cls: string; glyph: string }> = {
  start: { label: msg("Start"), cls: "k-start", glyph: "▶" }, do: { label: msg("Do"), cls: "k-do", glyph: "◆" }, if: { label: msg("If"), cls: "k-if", glyph: "?" }, wait: { label: msg("Wait until"), cls: "k-wait", glyph: "◷" }, stop: { label: msg("Stop"), cls: "k-stop", glyph: "■" },
};
// The "+ Add step" menu: grouped, one plain line each; click adds after the
// selected step, drag drops it where you let go.
const GROUPS: { name: string; items: [GKind, string | undefined, string, string][] }[] = [
  { name: msg("Find"), items: [["do", "people", msg("Find people"), msg("The missing buying roles, with work emails")], ["do", "research", msg("Research"), msg("News, jobs and site changes, saved on the account")]] },
  { name: msg("Your Claude writes"), items: [["do", "page", msg("Page"), msg("A page for this account · you approve")], ["do", "case", msg("Business case page"), msg("The numbers for the buyer · you approve")], ["do", "post", msg("Rep post"), msg("A LinkedIn post for the rep · the rep approves")], ["do", "brief", msg("Brief for the rep"), msg("What to say and why now · the rep approves")]] },
  { name: msg("Reach"), items: [["do", "aud", msg("Ad audience"), msg("The buying group into the stage's LinkedIn audience")], ["do", "ads", msg("LinkedIn ads"), msg("Drafts the stage's campaign · you launch")], ["do", "mail", msg("Mail"), msg("A postcard or gift · you approve")], ["do", "invite", msg("Event invite"), msg("A printed invite or gift · you approve")], ["do", "tell", msg("Tell the rep"), msg("A Slack message with the why")]] },
  { name: msg("Sales"), items: [["do", "email", msg("Email"), msg("To the buying roles you pick · your Claude writes · you approve")], ["do", "linkedin", msg("LinkedIn task"), msg("Connect or message, a task for the owner")], ["do", "crm", msg("Update HubSpot"), msg("The next step on the account's HubSpot card")], ["do", "program", msg("1:1 program"), msg("Moves the account to 1:1 with its own page and ads")]] },
  { name: msg("Logic"), items: [["if", undefined, msg("If"), msg("Split on a check, yes or no")], ["wait", undefined, msg("Wait until"), msg("A visit, a reply, a click or some days")], ["stop", undefined, msg("Stop"), msg("The account leaves the play here")]] },
];
const USES = [msg("Research: how we can help"), msg("Latest findings"), msg("Buying group names"), msg("Pages they visited")];
const needsYes = (itemText?: string) => itemText === "page" || itemText === "case" || itemText === "post" || itemText === "brief" || itemText === "mail" || itemText === "invite" || itemText === "email";
const isAi = (itemText?: string) => TPL[itemText ?? ""]?.kind === "ai";
const isWriting = (itemText?: string) => itemText === "page" || itemText === "case" || itemText === "post" || itemText === "brief" || itemText === "email";
const glyph = (x: GNode) => (x.kind === "do" ? (isAi(x.tpl) ? "✦" : TPL[x.tpl ?? ""]?.kind === "data" ? "◆" : "→") : KIND[x.kind].glyph);
const cls = (x: GNode) => (x.kind === "do" ? (isAi(x.tpl) ? "k-ai" : "k-do") : KIND[x.kind].cls);
const title = (x: GNode) => (x.kind === "do" ? TPL[x.tpl ?? ""]?.name ?? t("Do") : KIND[x.kind].label);
function sub(x: GNode, stage: Stage) {
  if (x.kind === "start") { const s = x.start!; return [s.stage ? t("Enters {stage}", { stage: tx(STAGE_LABEL[stage]) }) : "", s.signal ? `or: ${s.signal.toLowerCase()}` : "", (s.signals ?? []).length ? `or: ${s.signals!.length === 1 ? TRIGGERS.find((itemText) => itemText.key === s.signals![0])?.label.toLowerCase() : t("{length} signals", { length: s.signals!.length })}` : "", s.schedule ? `or: ${s.schedule.toLowerCase()}` : "", s.picked.length ? t("or: {length} picked", { length: s.picked.length }) : ""].filter(Boolean).join(" · ") || t("Pick what starts the play"); }
  if (x.kind === "do") {
    const who = x.tpl === "post" || x.tpl === "brief" ? t("Your Claude writes · the rep approves") : x.tpl === "page" || x.tpl === "case" ? t("Your Claude writes · you approve")
      : x.tpl === "email" ? t("To the {value1} · you approve", { value1: (x.email?.roles?.length ? x.email.roles : ["Champion"]).join(", ").toLowerCase() }) : x.tpl === "linkedin" ? t("{value1} · a task for the owner", { value1: x.task === "message" ? "Message" : "Connect" })
      : x.tpl === "mail" || x.tpl === "invite" ? t("{value1} to the {value2} · you approve", { value1: x.mail?.kind === "gift" ? "Gift" : "Postcard", value2: (x.mail?.role ?? "Champion").toLowerCase() }) : "";
    return [who || GROUPS.flatMap((gr) => gr.items).find((it) => it[1] === x.tpl)?.[3] || "", x.onlyIf?.length ? t("only if {conditions}", { conditions: x.onlyIf.map((k) => tx(COND[k]).toLowerCase()).join(t(" and ")) }) : ""].filter(Boolean).join(" · ");
  }
  if (x.kind === "if") return tx(condText(x));
  if (x.kind === "wait") return x.until === "days" ? tn(x.days ?? 2, "{count} day", "{count} days") : t("{value1} · at most {value2} days", { value1: tx(UNTIL[x.until ?? "visit"]), value2: x.days ?? 7 });
  return t("Leaves the play here");
}
const outPorts = (x: GNode): ("yes" | "no" | undefined)[] => (x.kind === "if" ? ["yes", "no"] : x.kind === "stop" ? [] : [undefined]);
const portY = (x: GNode, l?: "yes" | "no") => x.y + (l === "yes" ? 22 : l === "no" ? 50 : NODE_H / 2);

/** The Steps tab of a play: the canvas (the play page around it has the header, tabs and Publish). */
export function PlayCanvas({ id, startSel, onBack }: { id: string; startSel?: string; onBack?: () => void }) {
  const s = useAbmFlow();
  const p = s.plays.find((x) => x.id === id);
  const can = useRef<HTMLDivElement>(null);
  const [sel, setSel] = useState<string | null>(startSel ?? null); const [selE, setSelE] = useState<string | null>(null);
  const [view, setView] = useState({ x: 0, y: 0, k: 1 });
  const [drag, setDrag] = useState<{ id: string; dx: number; dy: number; sx: number; sy: number; moved: boolean } | null>(null);
  const [pan, setPan] = useState<{ sx: number; sy: number; ox: number; oy: number } | null>(null);
  const [link, setLink] = useState<{ from: string; label?: "yes" | "no"; x: number; y: number } | null>(null);
  const [menu, setMenu] = useState(false);
  const noMail = useNoMail();
  // Plays are built by our team: blocks, connections and step settings are theirs. A customer changes the
  // Start block (what starts it, the schedule, accounts picked) and tests.
  const build = !!usePlaysWho()?.builder;
  const g: Graph = p ? p.gdraft ?? p.graph ?? { nodes: [], edges: [] } : { nodes: [], edges: [] };
  const isDraft = !!p?.gdraft; const v = (p?.version ?? 1) + (isDraft ? 1 : 0);
  const save = useCallback((ng: Graph) => { if (p) flow.editGraph(p.id, ng); }, [p]);
  const toCanvas = (cx: number, cy: number) => { const r = can.current!.getBoundingClientRect(); return { x: (cx - r.left - view.x) / view.k, y: (cy - r.top - view.y) / view.k }; };
  const fit = useCallback((nodes: GNode[] = g.nodes, minK = 0.5) => {
    if (!can.current || !nodes.length) return; const r = can.current.getBoundingClientRect();
    const x0 = Math.min(...nodes.map((n) => n.x)), y0 = Math.min(...nodes.map((n) => n.y)), x1 = Math.max(...nodes.map((n) => n.x + NODE_W)), y1 = Math.max(...nodes.map((n) => n.y + NODE_H));
    const k = Math.max(minK, Math.min(1, (r.width - 80) / (x1 - x0), (r.height - 80) / (y1 - y0)));
    setView({ k, x: (r.width - (x1 - x0) * k) / 2 - x0 * k, y: (r.height - (y1 - y0) * k) / 2 - y0 * k });
  }, [g.nodes]);
    const fitted = useRef(false);
  // A play laid out before the new spacing (or blocks dropped on top of each other) is tidied once when it opens.
  const tidied = useRef(false);
  useEffect(() => {
    if (tidied.current || !p || !g.nodes.length) return; tidied.current = true;
    const cramped = g.nodes.some((a, i) => g.nodes.some((b, j) => j > i && Math.abs(a.x - b.x) < NODE_W + 60 && Math.abs(a.y - b.y) < NODE_H + 30));
    if (cramped && p.gdraft && build) { const itemText = tidy(g); save(itemText); requestAnimationFrame(() => fit(itemText.nodes)); }
  }, [g.nodes.length]);   // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (!fitted.current && g.nodes.length && can.current) { fitted.current = true; fit(); } }, [g.nodes.length, fit]);
// The side panel takes 360 px: re-fit when it opens or closes, so no step hides under it or off the left.
  const panelOpen = !!sel;
  useEffect(() => { if (!g.nodes.length) return; const itemText = requestAnimationFrame(() => {
    // Readable first (80 % or more); if the play is wider than that, center the open step instead.
    const r = can.current?.getBoundingClientRect(); const n = g.nodes.find((x) => x.id === sel);
    fit(undefined, n ? 0.8 : 0.5);   // panel closed: the whole play; open: readable, with the open step in view
    if (r && n) setView((v) => { const sx = n.x * v.k + v.x; return sx < 20 || sx + NODE_W * v.k > r.width - 20 ? { ...v, x: r.width / 2 - (n.x + NODE_W / 2) * v.k } : v; });
  }); return () => cancelAnimationFrame(itemText); }, [panelOpen]);   // eslint-disable-line react-hooks/exhaustive-deps
  // Delete or Backspace removes a block (not Start) or a connection only while that block or connection has focus,
  // with Undo (UI audit B: a window-wide key deleted the selected step from anywhere).
  const undoable = useUndo();
  const latest = useRef({ g, save }); latest.current = { g, save };
  if (!p) return <div className="af"><Empty icon="zap" title={t("Play not found")} action={<Link className="btn small" href="/abm/plays">{t("All plays")}</Link>} /></div>;

  const at = flowThrough(s, p, g); const L = inPlay(s, p, g);
  const pos = (x: GNode) => (drag?.id === x.id ? { ...x, x: x.x + drag.dx, y: x.y + drag.dy } : x);
  const N = g.nodes.map(pos); const byId = (nid: string) => N.find((x) => x.id === nid);
  const make = (kind: GKind, tpl: string | undefined, x: number, y: number): GNode => {
    const itemText = tpl ? TPL[tpl] : undefined;
    return { id: newId(), kind, x, y, tpl, who: itemText?.who, approval: itemText?.approval, onlyIf: [], ...(kind === "if" ? { cond: "roles" as CondKey, n: 2 } : kind === "wait" ? { until: "visit" as const, days: 7 } : {}) };
  };
  const addAfter = (kind: GKind, tpl?: string) => {
    const from = N.find((x) => x.id === sel) ?? N[N.length - 1];
    const nn = make(kind, tpl, from ? from.x + COL_GAP : 300, from ? from.y + (g.edges.filter((e) => e.from === from.id).length * ROW_GAP) : 260);
    const label = from?.kind === "if" ? (["yes", "no"] as const).find((l) => !g.edges.some((e) => e.from === from.id && e.label === l)) : undefined;
    const edges = from && from.kind !== "stop" && !(from.kind === "if" && !label) ? [...g.edges, { id: newId(), from: from.id, to: nn.id, label }] : g.edges;
    save({ nodes: [...g.nodes, nn], edges }); setSel(nn.id); setSelE(null); reveal(nn);
  };
  // Keep a new block in view (the panel takes the right 360 px when a block is open).
  const reveal = (n: GNode) => { const r = can.current?.getBoundingClientRect(); if (!r) return; const w = r.width - (sel ? 0 : 360) - 40, h = r.height - 60;
    const sx = n.x * view.k + view.x, sy = n.y * view.k + view.y; let { x, y } = view;
    if (sx + NODE_W * view.k > w) x -= sx + NODE_W * view.k - w; if (sx < 20) x += 20 - sx; if (sy + NODE_H * view.k > h) y -= sy + NODE_H * view.k - h; if (sy < 40) y += 40 - sy;
    if (x !== view.x || y !== view.y) setView({ ...view, x, y }); };
  const connect = (from: string, to: string, label?: "yes" | "no") => {
    if (from === to || byId(to)?.kind === "start" || g.edges.some((e) => e.from === from && e.to === to && e.label === label)) return;
    const edges = label ? g.edges.filter((e) => !(e.from === from && e.label === label)) : g.edges;
    save({ ...g, edges: [...edges, { id: newId(), from, to, label }] });
  };
  // Pointer handling: move a block, pan the canvas, or drag a new connection.
  const onMove = (e: React.PointerEvent) => {
    if (drag) setDrag({ ...drag, dx: (e.clientX - drag.sx) / view.k, dy: (e.clientY - drag.sy) / view.k, moved: drag.moved || Math.abs(e.clientX - drag.sx) + Math.abs(e.clientY - drag.sy) > 3 });
    else if (pan) setView({ ...view, x: pan.ox + e.clientX - pan.sx, y: pan.oy + e.clientY - pan.sy });
    else if (link) { const c = toCanvas(e.clientX, e.clientY); setLink({ ...link, x: c.x, y: c.y }); }
  };
  const onUp = (e: React.PointerEvent) => {
    if (drag) { if (drag.moved) save({ ...g, nodes: g.nodes.map((x) => (x.id === drag.id ? { ...x, x: Math.round(x.x + drag.dx), y: Math.round(x.y + drag.dy) } : x)) }); setDrag(null); }
    if (pan) setPan(null);
    if (link) { const el = document.elementFromPoint(e.clientX, e.clientY)?.closest("[data-nid]") as HTMLElement | null; if (el?.dataset.nid) connect(link.from, el.dataset.nid, link.label); setLink(null); }
  };
  const onDrop = (e: React.DragEvent) => {
    e.preventDefault(); const raw = e.dataTransfer.getData("text/abm-block"); if (!raw || !build) return; const [kind, tpl] = raw.split(":") as [GKind, string];
    const c = toCanvas(e.clientX, e.clientY); const nn = make(kind, tpl || undefined, Math.round(c.x - NODE_W / 2), Math.round(c.y - NODE_H / 2));
    save({ ...g, nodes: [...g.nodes, nn] }); setSel(nn.id); setSelE(null);
  };
  const curve = (x1: number, y1: number, x2: number, y2: number) => { const m = Math.max(40, Math.abs(x2 - x1) / 2); return `M${x1},${y1} C${x1 + m},${y1} ${x2 - m},${y2} ${x2},${y2}`; };
  const edgePath = (e: GEdge) => { const a = byId(e.from), b = byId(e.to); if (!a || !b) return null; return { d: curve(a.x + NODE_W, portY(a, e.label), b.x, b.y + NODE_H / 2), mx: (a.x + NODE_W + b.x) / 2, my: (portY(a, e.label) + b.y + NODE_H / 2) / 2 }; };
  const count = (x: GNode) => {
    const xs = at[x.id] ?? [];
    if (x.kind === "start") return { t: tn(L.length, "{count} account in this play", "{count} accounts in this play"), w: false };
    if (x.kind === "if") { const yes = xs.filter((a) => meets(s.rules!, s, a, x.cond ?? "roles", x.n)).length; return { t: t("{yes} yes · {value2} no", { yes, value2: xs.length - yes }), w: false }; }
    if (x.kind === "do") { const r = runsFor(s, x, xs); const w = r.filter((a) => p.cells[a.id]?.[x.tpl ?? ""]?.state === "wait").length; const run = r.filter((a) => p.cells[a.id]?.[x.tpl ?? ""]?.state === "run").length;
      return w ? { t: t("{w} waiting for you", { w }), w: true } : { t: r.length ? t("{length} here{value2}", { length: r.length, value2: run ? t(" · {run} running", { run }) : "" }) : "", w: false }; }
    return { t: xs.length ? `${xs.length} ${x.kind === "stop" ? "stopped" : "waiting"}` : "", w: false };
  };
  const bad = isDraft ? problems(g) : [];
  const selN = N.find((x) => x.id === sel);
  const patch = (nid: string, o: Partial<GNode>) => save({ ...g, nodes: g.nodes.map((x) => (x.id === nid ? { ...x, ...o } : x)) });
  const remove = (nid: string) => {
    const gone = g.nodes.find((x) => x.id === nid); if (!gone || gone.kind === "start") return;
    const lost = g.edges.filter((x) => x.from === nid || x.to === nid);
    save({ nodes: g.nodes.filter((x) => x.id !== nid), edges: g.edges.filter((x) => x.from !== nid && x.to !== nid) }); setSel(null);
    undoable({ message: t("{value1} step deleted", { value1: title(gone) }), run: () => {}, onUndo: () => { const { g: cur, save: put } = latest.current; const ids = new Set([...cur.nodes.map((y) => y.id), nid]);
      put({ nodes: [...cur.nodes, gone], edges: [...cur.edges, ...lost.filter((e) => ids.has(e.from) && ids.has(e.to))] }); setSel(nid); } });
  };
  const unlink = (eid: string) => {
    const gone = g.edges.find((x) => x.id === eid); if (!gone) return;
    save({ ...g, edges: g.edges.filter((x) => x.id !== eid) }); setSelE(null);
    undoable({ message: t("Connection removed"), run: () => {}, onUndo: () => { const { g: cur, save: put } = latest.current; if (cur.nodes.some((y) => y.id === gone.from) && cur.nodes.some((y) => y.id === gone.to)) put({ ...cur, edges: [...cur.edges, gone] }); } });
  };
  const after = N.find((x) => x.id === sel) ?? N[N.length - 1];
  const menuItem = ([kind, tpl, label, line]: [GKind, string | undefined, string, string]) => {
    const fake = { id: "", kind, x: 0, y: 0, tpl } as GNode;
    return <button key={kind + (tpl ?? "")} className="pc-mi" draggable onDragStart={(e) => { e.dataTransfer.setData("text/abm-block", `${kind}:${tpl ?? ""}`); setMenu(false); }} onClick={() => { addAfter(kind, tpl); setMenu(false); }}>
      <i className={cls(fake)}>{glyph(fake)}</i><span><b>{tx(label)}</b><span>{tx(line)}</span></span></button>;
  };
  return (
    <>
      <div className={`pc-wrap ${selN ? "open" : ""}`}>

        <div ref={can} className={`pc-can ${pan ? "panning" : ""}`} onDragOver={(e) => e.preventDefault()} onDrop={onDrop} onPointerMove={onMove} onPointerUp={onUp} onPointerLeave={onUp}
          onPointerDown={(e) => { if (e.target === e.currentTarget || (e.target as HTMLElement).classList.contains("pc-layer")) { setSel(null); setSelE(null); setPan({ sx: e.clientX, sy: e.clientY, ox: view.x, oy: view.y }); } }}
          onWheel={(e) => { if (e.ctrlKey || e.metaKey) { const k = Math.max(0.4, Math.min(1.6, view.k * (e.deltaY > 0 ? 0.92 : 1.08))); setView({ ...view, k }); } else setView({ ...view, x: view.x - e.deltaX, y: view.y - e.deltaY }); }}>
          <div className="pc-layer" style={{ transform: `translate(${view.x}px,${view.y}px) scale(${view.k})` }}>
            <svg width="4000" height="3000" style={{ overflow: "visible" }}>
              {g.edges.map((e) => { const ep = edgePath(e); if (!ep) return null; return <g key={e.id}>
                <path d={ep.d} className={`pc-e ${selE === e.id ? "on" : ""}`} />
                {build && <path d={ep.d} className="pc-hit" onPointerDown={(ev) => { ev.stopPropagation(); setSelE(e.id); setSel(null); }} />}</g>; })}
              {link && (() => { const a = byId(link.from)!; return <path d={curve(a.x + NODE_W, portY(a, link.label), link.x, link.y)} className="pc-e temp" />; })()}
            </svg>
            {g.edges.map((e) => { const ep = edgePath(e); if (!ep) return null; return <span key={e.id}>
              {e.label && <span className={`pc-lab ${e.label === "yes" ? "y" : "n"}`} style={{ left: ep.mx - 14, top: ep.my - 10 }}>{tx(e.label)}</span>}
              {selE === e.id && <button type="button" className="pc-x" style={{ left: ep.mx - 11, top: ep.my + (e.label ? 12 : -11) }} title={t("Remove this connection")} aria-label={t("Remove this connection")} onClick={() => unlink(e.id)}>✕</button>}</span>; })}
            {N.map((x) => { const c = count(x); return (
              <div key={x.id} data-nid={x.id} tabIndex={0} role="button" aria-label={`${tx(title(x))}: ${tx(sub(x, p.stage))}`} onClick={() => { setSel(x.id); setSelE(null); }} onKeyDown={(e) => { if (e.target !== e.currentTarget) return;
                if (e.key === "Enter" || e.key === " ") { e.preventDefault(); setSel(x.id); setSelE(null); }
                else if (build && (e.key === "Delete" || e.key === "Backspace") && x.kind !== "start") { e.preventDefault(); remove(x.id); } }} className={`pc-n ${sel === x.id ? "sel" : ""} ${link && link.from !== x.id && x.kind !== "start" ? "target" : ""}`} style={{ left: x.x, top: x.y }}
                onPointerDown={(e) => { if ((e.target as HTMLElement).closest(".pt")) return; e.stopPropagation(); setSel(x.id); setSelE(null); if (build) setDrag({ id: x.id, dx: 0, dy: 0, sx: e.clientX, sy: e.clientY, moved: false }); }}>
                <div className="h"><i className={cls(x)}>{glyph(x)}</i><b>{tx(title(x))}</b>{c.t && <span className={`cn ${c.w ? "w" : ""}`} title={c.t}>{c.t.replace(/ in this play$/, "")}</span>}</div>
                {sub(x, p.stage) && <div className="d">{tx(sub(x, p.stage))}</div>}
                {x.kind !== "start" && <span className="pt l" />}
                {build && outPorts(x).map((l) => <span key={tx(l ?? "") ?? "o"} className={`pt r ${l ?? ""}`} style={{ top: portY(x, l) - x.y - 6 }} title={l ? t("Drag to the block for “{l}”", { l }) : t("Drag to the next block")}
                  onPointerDown={(e) => { e.stopPropagation(); const c2 = toCanvas(e.clientX, e.clientY); setLink({ from: x.id, label: l, x: c2.x, y: c2.y }); }} />)}
              </div>); })}
          </div>
          {!g.nodes.length && <div className="pc-empty"><Empty icon="zap" title={t("An empty play")} text={build ? t("Start with + Add step.") : t("Your GTM Engineers team adds the steps.")} /></div>}
          {build && <div className="pc-add">
            <button className="btn small primary" onClick={() => setMenu(!menu)} aria-expanded={menu}>{t("+ Add step")}</button>
            {after && !menu && <span className="small dim">{t("after {value}", { value: title(after) })}</span>}
            {menu && <div className="pc-menu" role="menu">{GROUPS.map((gr) => <div key={gr.name}><div className="pc-mh">{tx(gr.name)}</div>{gr.items.filter((it) => !(noMail && (it[1] === "mail" || it[1] === "invite"))).map(menuItem)}</div>)}
              <div className="tiny dim" style={{ padding: "6px 10px 2px" }}>{t("Click adds it after {value} · or drag it onto the canvas", { value: after ? title(after) : t("Start") })}</div></div>}
          </div>}
          <span className="pc-note">{isDraft ? t("Draft · saved as you go · nothing runs until you publish") : t("v{version} is live · any change starts a draft of v{value2}", { version: p.version, value2: v + 1 })}{bad.length ? ` · ${bad[0]}` : ""}</span>
          <div className="pc-tools">{onBack && <button onClick={onBack}>{t("← Steps list")}</button>}{build && <>
            <button onClick={() => setView({ ...view, k: Math.max(0.4, view.k - 0.1) })} aria-label={t("Zoom out")}>−</button><span>{Math.round(view.k * 100)}%</span><button onClick={() => setView({ ...view, k: Math.min(1.6, view.k + 0.1) })} aria-label={t("Zoom in")}>+</button></>}
            <button onClick={() => fit()}>{t("Fit")}</button>{build && <button onClick={() => { const itemText = tidy(g); save(itemText); fit(itemText.nodes); }}>{t("Tidy up")}</button>}
          </div>
        </div>
        {selN && <Panel key={selN.id} p={p} x={g.nodes.find((y) => y.id === selN.id)!} g={g} here={at[selN.id] ?? []} all={L} patch={patch} remove={remove} connect={connect} unlink={unlink} build={build} close={() => setSel(null)} />}
      </div>
      <Toaster position="top-end" />
    </>
  );
}

function Panel({ p, x, g, here, all, patch, remove, connect, unlink, build, close }: { p: NonNullable<ReturnType<typeof useAbmFlow>["plays"][number]>; x: GNode; g: Graph; here: Account[]; all: Account[]; patch: (id: string, o: Partial<GNode>) => void; remove: (id: string) => void; connect: (from: string, to: string, label?: "yes" | "no") => void; unlink: (edgeId: string) => void; build: boolean; close: () => void }) {
  const s = useAbmFlow(); const [pick, setPick] = useState("");
  const runs = x.kind === "do" ? runsFor(s, x, here) : here;
  const [acc, setAcc] = useState(runs[0]?.id ?? "");
  const [tried, setTried] = useState<RunStep | null>(null);
  const testOn = (x.kind === "do" || x.kind === "if") ? (x.kind === "do" ? runs : here).length ? (x.kind === "do" ? runs : here) : all : [];
  const accId = acc && testOn.some((a) => a.id === acc) ? acc : testOn[0]?.id;
  const chips = <T extends string>(opts: [T, string][], v: T | undefined, on: (v: T) => void, dis?: (v: T) => boolean) => <div className="chips">{opts.map(([k, l]) => <button key={k} className={v === k ? "on" : ""} disabled={dis?.(k)} onClick={() => on(k)}>{tx(l)}</button>)}</div>;
  const st = x.start;
  const path = (l: "yes" | "no") => { const e = g.edges.find((y) => y.from === x.id && y.label === l); const to = e ? g.nodes.find((y) => y.id === e.to) : undefined; return to ? (to.kind === "do" ? TPL[to.tpl ?? ""]?.name : KIND[to.kind].label) : undefined; };
  const yes = here.filter((a) => (x.cond ? meetsLocal(s, a, x) : false));
  return (
    <div className="pc-panel">
      <header><i className={cls(x)}>{glyph(x)}</i><b>{tx(title(x))}</b><span className="grow" style={{ flex: 1 }} /><button className="btn ghost small" onClick={close} aria-label={t("Close")}>✕</button></header>
      <div className="in">
        {x.kind === "start" && st && (<>
          <div className="f"><span>{t("Start when (any of)")}</span>
            <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={st.stage} onChange={(e) => patch(x.id, { start: { ...st, stage: e.target.checked } })} />{t("An account enters")} <b>{tx(STAGE_LABEL[p.stage])}</b></label>
            <div className="small" style={{ marginTop: 4 }}>{t("A signal")}<div className="col" style={{ gap: 4, marginTop: 6 }}>{TRIGGERS.map((itemText) => { const on = (st.signals ?? []).includes(itemText.key) || (itemText.key === "pricing" && st.signal === SIGNALS[0]) || (itemText.key === "champion" && st.signal === SIGNALS[1]);
              return <label key={itemText.key} className="row small" style={{ gap: 8 }}><input type="checkbox" checked={on} onChange={(e) => patch(x.id, { start: { ...st, signal: undefined, signals: e.target.checked ? [...new Set([...(st.signals ?? []), itemText.key])] : (st.signals ?? []).filter((k) => k !== itemText.key) } })} />{tx(itemText.label)}</label>; })}</div></div>
            <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={!!st.schedule} onChange={(e) => patch(x.id, { start: { ...st, schedule: e.target.checked ? SCHEDULES_G[0] : undefined } })} />{t("On a schedule")} {st.schedule && <select className="input in" value={st.schedule} onChange={(e) => patch(x.id, { start: { ...st, schedule: e.target.value } })} aria-label={t("Schedule")}>{SCHEDULES_G.map((k) => <option key={k} value={k}>{tx(k)}</option>)}</select>}</label>
            <div className="small">{t("Accounts I pick")} <div className="row" style={{ gap: 6, flexWrap: "wrap", marginTop: 6 }}>{st.picked.map((id) => { const a = s.accounts.find((y) => y.id === id); return a ? <span key={id} className="tag mute">{a.name} <button className="linkx" onClick={() => patch(x.id, { start: { ...st, picked: st.picked.filter((y) => y !== id) } })} aria-label={t("Remove {name}", { name: a.name })}>✕</button></span> : null; })}
                <select className="input in" value={pick} onChange={(e) => { if (e.target.value) patch(x.id, { start: { ...st, picked: [...st.picked, e.target.value] } }); setPick(""); }} aria-label={t("Add an account")}><option value="">{t("+ Add an account")}</option>{s.accounts.filter((a) => !st.picked.includes(a.id)).map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select></div></div>
          </div>
          <div className="f"><span>{t("Only for")}</span>{chips([["all", t("All")], [msg("1:1 and 1:few"), msg("1:1 and 1:few")], ["1:1", "1:1"]], st.only, (v) => patch(x.id, { start: { ...st, only: v } }))}</div>
          <div className="f"><span>{t("Leaves the play when")}</span><div className="small">{t("It moves to {value}, or after", { value: nextStageLabel(p.stage) })} <select className="input in" value={st.leaveDays ?? 45} onChange={(e) => patch(x.id, { start: { ...st, leaveDays: +e.target.value } })} aria-label={t("Days")}>{[30, 45, 60, 90].map((d) => <option key={d} value={d}>{tn(d, "{count} day", "{count} days")}</option>)}</select></div></div>
          <div className="f"><span>{t("With other plays")}</span><div className="small dim">{t("An account can be in several plays at once.")} <Link href="/abm/settings?tab=limits">{t("Contact limits")}</Link> {t("keep it to {adsPerWeek} ads and {postsPerWeek} rep post a person a week.", { adsPerWeek: s.limits!.adsPerWeek, postsPerWeek: s.limits!.postsPerWeek })}</div></div>
        </>)}
        {/* A step's settings are our team's: shown, not changed, for customers. */}
        <fieldset disabled={!build} className="col" style={{ border: 0, padding: 0, margin: 0, minWidth: 0, gap: "inherit", display: x.kind === "start" ? "none" : "flex" }} title={build ? undefined : t("Built by your GTM Engineers team · Ask for a change from Plays")}>
        {x.kind === "do" && (<>
          <div className="small dim" style={{ marginTop: -4 }}>{GROUPS.flatMap((gr) => gr.items).find((it) => it[1] === x.tpl)?.[3]}</div>
          {isWriting(x.tpl) && <div className="f"><span>{t("Your Claude uses")}</span><div className="checkchips">{USES.map((u) => { const on = (x.uses ?? []).includes(u); return <button key={u} type="button" className={`checkchip ${on ? "on" : ""}`} onClick={() => patch(x.id, { uses: on ? (x.uses ?? []).filter((y) => y !== u) : [...(x.uses ?? []), u] })}><span className="checkbox" aria-hidden="true">{on ? "✓" : ""}</span><span>{tx(u)}</span></button>; })}</div></div>}
          {needsYes(x.tpl) && <div className="f"><span>{t("Who approves")}</span>{chips([[t("{value1} approves", { value1: s.plan.lead || t("You") }), s.plan.lead ? `${s.plan.lead} (you)` : t("You")], [t("The rep approves"), t("The account's rep")]], x.approval ?? (x.tpl === "post" || x.tpl === "brief" ? t("The rep approves") : t("{value1} approves", { value1: s.plan.lead || t("You") })), (v) => patch(x.id, { approval: v }))}</div>}
          {(x.tpl === "mail" || x.tpl === "invite") && <MailBlockFields x={x} patch={patch} />}
          {x.tpl === "email" && <>
            <div className="f"><span>{t("To")}</span><div className="chips" style={{ flexWrap: "wrap" }}>{ROLE_LIST.map((r) => { const roles = x.email?.roles?.length ? x.email.roles : [t("Champion")]; const on = roles.includes(r);
              return <button key={r} className={on ? "on" : ""} onClick={() => patch(x.id, { email: { angle: x.email?.angle ?? "", roles: on ? roles.filter((y) => y !== r) : [...roles, r] } })}>{tx(r)}</button>; })}</div>
              <div className="tiny dim">{t("One email per person with a work email. Nobody gets two from plays in 7 days.")}</div></div>
            <div className="f"><span>{t("Lead with")}</span><textarea className="input" rows={2} placeholder={t("Describe the signal")} value={x.email?.angle ?? ""} onChange={(e) => patch(x.id, { email: { roles: x.email?.roles ?? [msg("Champion")], angle: e.target.value } })} aria-label={t("Lead with")} /></div>
          </>}
          {x.tpl === "linkedin" && <div className="f"><span>{t("Task")}</span>{chips([["connect", t("Connect")], ["message", t("Message")]], x.task ?? "connect", (v) => patch(x.id, { task: v }))}</div>}
          {x.tpl === "crm" && <>
            <div className="f"><span>{t("Next step for")}</span>{chips([["sales", t("Sales")], ["marketing", t("Marketing")]], x.crm?.who ?? "sales", (v) => patch(x.id, { crm: { text: x.crm?.text ?? "", who: v } }))}</div>
            <div className="f"><span>{t("Next step")}</span><input className="input" placeholder={t("Button text")} value={x.crm?.text ?? ""} onChange={(e) => patch(x.id, { crm: { who: x.crm?.who ?? "sales", text: e.target.value } })} aria-label={t("Next step")} /></div>
          </>}
          <div className="f"><span>{t("Only run if")}</span>
            {(x.onlyIf ?? []).map((k, i) => <div key={k} className="cond">{i > 0 && <span className="dim">{t("and")}</span>}<span className="tag mute">{tx(COND[k])}</span><button className="linkx" onClick={() => patch(x.id, { onlyIf: (x.onlyIf ?? []).filter((y) => y !== k) })} aria-label={t("Remove condition")}>✕</button></div>)}
            <select className="input in" value="" onChange={(e) => e.target.value && patch(x.id, { onlyIf: [...(x.onlyIf ?? []), e.target.value as CondKey] })} aria-label={t("Add a condition")}><option value="">{t("+ Add a condition")}</option>{(["prio", "nopage", "noEb"] as CondKey[]).filter((k) => !(x.onlyIf ?? []).includes(k)).map((k) => <option key={k} value={k}>{tx(COND[k])}</option>)}</select></div>
          {runs.length > 0 && <div className="f"><span>{t("Here now")}</span>{runs.slice(0, 5).map((a) => { const c = p.cells[a.id]?.[x.tpl ?? ""];
            return <div key={a.id} className="pth"><span className="row" style={{ gap: 6 }}><Logo a={a} size={16} />{a.name}{c && <span className="dim"> · {tx(c.v)}</span>}</span>{c?.state === "wait" ? <Link href={`/abm/plays/${p.id}?account=${a.id}&step=${x.tpl}`}>{t("Review")}</Link> : null}</div>; })}
            {here.length > runs.length && <div className="tiny dim">{t("{value} skipped by “only run if”", { value: here.length - runs.length })}</div>}</div>}
        </>)}
        {x.kind === "if" && (<>
          <div className="f"><span>{t("Check")}</span><select className="input" value={x.cond ?? "roles"} onChange={(e) => patch(x.id, { cond: e.target.value as CondKey })} aria-label={t("Check")}>{(Object.keys(COND) as CondKey[]).map((k) => <option key={k} value={k}>{tx(COND[k])}</option>)}</select>
            {(x.cond === "roles" || x.cond === "pricing" || !x.cond) && <div className="small">{t("at least")} <select className="input in" value={x.n ?? 2} onChange={(e) => patch(x.id, { n: +e.target.value })} aria-label={t("At least")}>{[1, 2, 3, 4].map((k) => <option key={k} value={k}>{k}</option>)}</select></div>}</div>
          <div className="f"><span>{t("When")}</span>{chips([["now", t("Right after the steps before")], ["daily", t("Every day until true")]], x.every ? "daily" : "now", (v) => patch(x.id, { every: v === "daily" }))}</div>
          <div className="f"><span>{t("Paths")}</span>
            <div className="pth"><span><b style={{ color: "var(--ok,#0f6b4a)" }}>{t("Yes")}</b> → {path("yes") ?? <span className="dim">{t("drag from the top dot")}</span>}</span><span className="dim">{yes.length} · {yes.slice(0, 2).map((a) => a.name).join(", ")}</span></div>
            <div className="pth"><span><b style={{ color: "#9a5b00" }}>{t("No")}</b> → {path("no") ?? <span className="dim">{t("drag from the bottom dot")}</span>}</span><span className="dim">{here.length - yes.length}</span></div></div>
          <div className="small dim">{t("Uses the stage rules: who counts and how old a signal can be.")}</div>
        </>)}
        {x.kind === "wait" && (<>
          <div className="f"><span>{t("Wait until")}</span><select className="input" value={x.until ?? "visit"} onChange={(e) => patch(x.id, { until: e.target.value as GNode["until"] })} aria-label={t("Until")}>{Object.entries(UNTIL).map(([k, l]) => <option key={k} value={k}>{tx(l)}</option>)}</select></div>
          <div className="f"><span>{x.until === "days" ? t("For") : t("At most")}</span><select className="input in" value={x.days ?? 7} onChange={(e) => patch(x.id, { days: +e.target.value })} aria-label={t("Days")}>{[1, 2, 3, 5, 7, 14, 30].map((d) => <option key={d} value={d}>{tn(d, "{count} day", "{count} days")}</option>)}</select></div>
          <div className="small dim">{t("{length} waiting here now.", { length: here.length })}</div>
        </>)}
        {x.kind === "stop" && <div className="small">{t("Accounts that get here leave the play. They stay on the list and in their stage.")}</div>}
        </fieldset>
        {/* The keyboard way to wire blocks (dragging from a dot is pointer-only): connect and remove from here. */}
        {build && outPorts(x).map((l) => { const out = g.edges.filter((e) => e.from === x.id && e.label === l); const name = (nid: string) => { const n = g.nodes.find((y) => y.id === nid); return n ? title(n) : ""; };
          const targets = g.nodes.filter((n) => n.id !== x.id && n.kind !== "start" && !out.some((e) => e.to === n.id));
          return <div key={tx(l ?? "") ?? "o"} className="f"><span>{l === "yes" ? t("If yes, goes to") : l === "no" ? t("If no, goes to") : t("Goes to")}</span>
            {out.map((e) => <div key={e.id} className="cond"><span className="tag mute">{name(e.to)}</span><button type="button" className="linkx" onClick={() => unlink(e.id)} aria-label={t("Remove the connection to {value1}", { value1: name(e.to) })}>✕</button></div>)}
            {targets.length > 0 && (l === undefined || !out.length) && <select className="input in" value="" onChange={(e) => e.target.value && connect(x.id, e.target.value, l)} aria-label={l ? t("If {l}, connect to", { l }) : t("Connect to")}><option value="">{t("+ Connect to a step")}</option>{targets.map((n) => <option key={n.id} value={n.id}>{tx(title(n))}{sub(n, p.stage) ? ` · ${sub(n, p.stage)}` : ""}</option>)}</select>}
          </div>; })}
      </div>
      <Status className="pc-test small">{tried && <><b>{t("Test ·")} {testOn.find((a) => a.id === accId)?.name}</b><span>{tx(tried.out)}</span>{tried.why && <span className="dim">{tx(tried.why)}</span>}<span className="dim">{t("{value} · nothing sent", { value: tried.credits ? t("{value1} when it runs", { value1: cents(tried.credits) }) : t("Free") })}</span></>}</Status>
      <footer>
        {x.kind !== "start" && build && <button type="button" className="btn ghost small" onClick={() => remove(x.id)}>{t("Delete step")}</button>}
        <span className="grow" style={{ flex: 1 }} />
        {testOn.length > 0 && accId && <><select className="input in" style={{ maxWidth: 170 }} value={accId} onChange={(e) => { setAcc(e.target.value); setTried(null); }} aria-label={t("Account")}>{testOn.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}</select>
          <button className="btn small" title={t("Shows what this block would do for this account and what it costs. Nothing is sent or saved.")} onClick={() => setTried(testBlock(s, p, g, x.id, accId))}>{t("Test")}</button></>}
        {x.kind === "start" && <span className="small dim">{tn(all.length, "{count} account would start", "{count} accounts would start")}</span>}
      </footer>
    </div>
  );
}
// The If panel counts yes with the same check flowThrough uses.
const meetsLocal = (s: ReturnType<typeof useAbmFlow>, a: Account, x: GNode) => meets(s.rules!, s, a, x.cond ?? "roles", x.n);

/** The steps as a list: one row per step, in order, at full size; Edit opens that step. */
/** The new-look panels (agent-abm/live-plays.tsx) read a play's steps the same way: in order from Start, each with its
 *  name, its line and the branch it sits on. */
export function playOrder(g: Graph): { n: GNode; branch: string }[] {
  const start = g.nodes.find((x) => x.kind === "start");
  const order: GNode[] = []; const seen = new Set<string>(); const q = start ? [start] : [];
  while (q.length) { const n = q.shift()!; if (seen.has(n.id)) continue; seen.add(n.id); order.push(n); for (const e of g.edges.filter((x) => x.from === n.id).sort((a, b) => (a.label === "no" ? 1 : 0) - (b.label === "no" ? 1 : 0))) { const itemText = g.nodes.find((x) => x.id === e.to); if (itemText) q.push(itemText); } }
  for (const n of g.nodes) if (!seen.has(n.id)) order.push(n);
  return order.map((n) => { const e = g.edges.find((x) => x.to === n.id && x.label); return { n, branch: e ? (e.label === "yes" ? t("If yes") : t("If no")) : "" }; });
}
export const stepTitle = title, stepSub = sub;

export function PlaySteps({ id, onEdit }: { id: string; onEdit: (nodeId?: string) => void }) {
  const s = useAbmFlow(); const p = s.plays.find((x) => x.id === id);
  const build = !!usePlaysWho()?.builder;
  if (!p) return null;
  const g: Graph = p.gdraft ?? p.graph ?? { nodes: [], edges: [] };
  const start = g.nodes.find((x) => x.kind === "start");
  const order: GNode[] = []; const seen = new Set<string>(); const q = start ? [start] : [];
  while (q.length) { const n = q.shift()!; if (seen.has(n.id)) continue; seen.add(n.id); order.push(n); for (const e of g.edges.filter((x) => x.from === n.id).sort((a, b) => (a.label === "no" ? 1 : 0) - (b.label === "no" ? 1 : 0))) { const itemText = g.nodes.find((x) => x.id === e.to); if (itemText) q.push(itemText); } }
  for (const n of g.nodes) if (!seen.has(n.id)) order.push(n);
  const branch = (n: GNode) => { const e = g.edges.find((x) => x.to === n.id && x.label); return e ? (e.label === "yes" ? t("If yes") : t("If no")) : ""; };
  return (
    <div className="plsteps">
      <div className="spread" style={{ marginBottom: 12 }}><b>{t("{length} steps", { length: order.length })}</b>{build && <button className="btn small" onClick={() => onEdit()}>{t("Open the builder")}</button>}</div>
      <ol className="plsteplist">{order.map((n, i) => (
        <li key={n.id} className="plstep">
          <span className={`plstepn ${cls(n)}`}>{i + 1}</span>
          <span className="col" style={{ gap: 2, minWidth: 0, flex: 1 }}><b>{branch(n) && <span className="tag mute" style={{ marginRight: 6 }}>{branch(n)}</span>}{tx(title(n))}</b><small>{sub(n, p.stage)}</small></span>
          {(build || n.kind === "start") && <button className="btn small" onClick={() => onEdit(n.id)}>{t("Edit")}</button>}
        </li>))}
      </ol>
    </div>
  );
}

/** Plays › Add a ready play: a gallery grouped by the stage each play starts at, with Add on each. */
export function NewPlayButton({ builder = true, onAsk }: { builder?: boolean; onAsk?: () => void } = {}) {
  const router = useRouter(); const [open, setOpen] = useState(false);
  const stages = STAGES.filter((x) => PLAY_TEMPLATES.some((itemText) => itemText.stage === x));
  return <>
    <button className="btn primary small" onClick={() => setOpen(true)}>{builder ? t("New play") : t("Add a ready play")}</button>
    {open && <Modal wide onClose={() => setOpen(false)}>
      <div className="spread"><h2 style={{ margin: 0 }}>{builder ? t("New play") : t("Add a ready play")}</h2><button className="btn ghost small" onClick={() => setOpen(false)}>{t("Close")}</button></div>
      <div className="col" style={{ gap: 18 }}>
        {stages.map((st) => <section key={st}><h3 className="nclab">{t("Starts at {value}", { value: tx(STAGE_LABEL[st]) })}</h3>
          <div className="plgal">{PLAY_TEMPLATES.filter((itemText) => itemText.stage === st).map((itemText) => <div key={itemText.key} className="plgalc"><b>{tx(itemText.name)}</b><small>{tx(itemText.description)}</small>
            <button className="btn small" onClick={() => { const id = flow.newPlayFrom(itemText.key); router.push(`/abm/plays/${id}?tab=steps`); }}>{t("Add play")}</button></div>)}</div></section>)}
        {builder ? <section><h3 className="nclab">{t("Blank, for a stage")}</h3><div className="chips" style={{ flexWrap: "wrap" }}>{STAGES.filter((x) => x !== "won").map((x: Stage) => <button key={x} onClick={() => { const id = flow.newPlay(x); router.push(`/abm/plays/${id}?tab=steps`); }}>{tx(STAGE_LABEL[x])}</button>)}</div></section>
          : onAsk && <div className="spread"><span className="small dim">{t("Need a play that isn’t here? Our team builds it.")}</span><button className="btn small" onClick={() => { setOpen(false); onAsk(); }}>{t("Ask for a play")}</button></div>}
      </div>
    </Modal>}
  </>;
}
