"use client";
// Outbound › a play › Steps: the play's step list as blocks (Start → If → Do … → where it goes). The table engine runs it
// row by row; every edit here is an edit of that list (lib/play-canvas.ts), saved to the draft. Steps only slide along
// their row, so the picture is always one the engine can run. Counts come from the latest run's table.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import { Empty } from "@/components/ui";
import { post } from "@/components/outbound-agent";
import * as C from "@/lib/play-canvas";
import type { PlaySpec } from "@/pipeline/plays/templates";
import { cents } from "@/lib/money";

export type CanvasData = {
  play: { id: string; name: string; status: string; version: number; template: string; entity: string; trigger: any; spec: any; next_run_at?: string | null };
  ready: boolean; changed: boolean; webhook_url: string; trigger_label: string;
  runs: { id: string; test: boolean; table_id: string | null; status: string; records_in: number; summary: any }[];
  canvas?: { table_id: string | null; counts: Record<string, Record<string, number>>; test_credits: Record<string, number>; segments: { id: string; name: string; kind: string; count: number }[]; tables?: { id: string; name: string; columns: { key: string; name: string }[] }[] };
  segment?: { id: string; name: string } | null;
};

const GLYPH: Record<string, [string, string]> = { start: ["▶", "k-start"], if: ["?", "k-if"], split: ["⑂", "k-if"], dest: ["→", "k-start"], end: ["■", "k-stop"] };
const look = (b: C.Block): [string, string] => (b.kind === "do" ? (b.step?.kind === "ai" || b.step?.kind === "judge" ? ["✦", "k-ai"] : b.step?.kind === "formula" ? ["ƒ", "k-wait"] : b.step?.kind === "action" ? ["→", "k-start"] : ["◆", "k-do"]) : GLYPH[b.kind]!);
const GROUPS = ["Find", "Your Claude writes", "Reach", "Logic"] as const;
const n = (x: number) => x.toLocaleString("en-US");
const curve = (x1: number, y1: number, x2: number, y2: number) => { const m = Math.max(40, Math.abs(x2 - x1) / 2); return `M${x1},${y1} C${x1 + m},${y1} ${x2 - m},${y2} ${x2},${y2}`; };

export function PlayCanvas({ d, build = false, onChanged, onSelect, onAsk, open, startLabel }: { d: CanvasData; startLabel?: string; build?: boolean; onChanged: () => void; onSelect?: (open: boolean) => void; onAsk?: (text: string) => void; open?: string }) {
  const spec: PlaySpec = d.play.spec?.columns ? d.play.spec : { entity: (d.play.entity as any) ?? "company", source: { type: "input" }, columns: [], writeback: true, destinations: [] };
  const g = useMemo(() => C.specToGraph(spec), [JSON.stringify(spec)]); // eslint-disable-line react-hooks/exhaustive-deps
  const can = useRef<HTMLDivElement>(null);
  const [sel, setSel] = useState<string | null>(open ?? null);
  const [view, setView] = useState({ x: 40, y: 60, k: 1 });
  const [pan, setPan] = useState<{ sx: number; sy: number; ox: number; oy: number } | null>(null);
  const [drag, setDrag] = useState<{ id: string; sx: number; dx: number; moved: boolean } | null>(null);
  const [menu, setMenu] = useState(false);
  const [ask, setAsk] = useState<{ item: C.MenuItem; text: string; fields: Record<string, any> } | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // Plays are built by our team: steps, splits, conditions and words are theirs (build). A customer changes
  // only when it runs and over which segment (canStart).
  const canStart = d.ready || d.play.template === "custom";
  const canEdit = build && canStart;
  const selB = g.blocks.find((b) => b.id === sel) ?? null;
  useEffect(() => { onSelect?.(!!selB); }, [!!selB]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { if (sel && !g.blocks.some((b) => b.id === sel)) setSel(null); }, [g, sel]);

  const edit = useCallback(async (e: any, then?: (spec: PlaySpec) => void) => {
    setErr(null); setBusy(true);
    const { ok, j } = await post(`/api/outbound/plays/${d.play.id}`, { action: "edit", edit: e });
    setBusy(false);
    if (!ok) { setErr(j.error ?? "Couldn't save"); return false; }
    then?.(j.spec); onChanged();
    return true;
  }, [d.play.id, onChanged]);

  // Fit the whole play (or, with a step open, keep it readable with the step in view).
  const fit = useCallback((minK = 0.5) => {
    const r = can.current?.getBoundingClientRect(); if (!r || !g.blocks.length) return;
    const x0 = Math.min(...g.blocks.map((b) => b.x)), y0 = Math.min(...g.blocks.map((b) => b.y)) - 30;
    const x1 = Math.max(...g.blocks.map((b) => b.x + b.w)), y1 = Math.max(...g.blocks.map((b) => b.y + C.BLOCK_H));
    const k = Math.max(minK, Math.min(1, (r.width - 80) / (x1 - x0), (r.height - 120) / (y1 - y0)));
    const w = (x1 - x0) * k;
    setView({ k, x: w < r.width - 80 ? (r.width - w) / 2 - x0 * k : 40 - x0 * k, y: 96 - y0 * k });
  }, [g]);
  const fitted = useRef(false);
  useEffect(() => { if (!fitted.current && can.current) { fitted.current = true; requestAnimationFrame(() => fit(0.72)); } }, [fit]);
  // Opening or closing the panel re-fits; picking another step with the panel open keeps that step in view.
  const wasOpen = useRef(false);
  useEffect(() => { const t = requestAnimationFrame(() => {
    if (wasOpen.current !== !!selB) fit(0.9);
    wasOpen.current = !!selB;
    const r = can.current?.getBoundingClientRect();
    if (r && selB) setView((v) => { const sx = selB.x * v.k + v.x, sy = selB.y * v.k + v.y; const out = sx < 20 || sx + selB.w * v.k > r.width - 20; const outY = sy < 50 || sy + C.BLOCK_H * v.k > r.height - 50;
      return out || outY ? { ...v, ...(out ? { x: r.width / 2 - (selB.x + selB.w / 2) * v.k } : {}), ...(outY ? { y: r.height / 2 - (selB.y + C.BLOCK_H / 2) * v.k } : {}) } : v; });
  }); return () => cancelAnimationFrame(t); }, [sel]); // eslint-disable-line react-hooks/exhaustive-deps

  // Latest run: records in, each step's cells, the split's paths, what each destination did.
  const run = d.runs.find((r) => r.table_id) ?? null;
  const counts = d.canvas?.counts ?? {};
  const destText = (b: C.Block) => (run?.summary?.destinations ?? []).find((x: any) => x.label === b.destSpec?.label)?.text as string | undefined;
  const badge = (b: C.Block): { t: string; title: string; w?: boolean } | null => {
    if (!run) return null;
    if (b.kind === "start") return { t: `${n(run.records_in)} in`, title: `${n(run.records_in)} ${spec.entity === "person" ? "people" : "companies"} in the last ${run.test ? "test" : "run"}` };
    const c = b.key ? counts[b.key] : undefined;
    if (b.kind === "do" || b.kind === "split") {
      if (!c) return null;
      const got = c.done ?? 0, skip = c.skipped ?? 0, miss = c.no_result ?? 0, hold = c.on_hold ?? 0, errs = c.error ?? 0, wait = (c.queued ?? 0) + (c.running ?? 0) + (c.empty ?? 0);
      const title = [`${got} got a value`, skip && `${skip} skipped`, miss && `${miss} not found`, hold && `${hold} on hold`, errs && `${errs} errors`, wait && `${wait} not run yet`].filter(Boolean).join(" · ");
      return hold ? { t: `${hold} on hold`, title, w: true } : { t: `${got}`, title };
    }
    if (b.kind === "if" && c) { const skip = c.skipped ?? 0; const all = Object.values(c).reduce((a, x) => a + x, 0); return { t: `${all - skip} yes`, title: `${all - skip} went on to the step · ${skip} skipped it` }; }
    if (b.kind === "dest") { const t = destText(b); return t ? { t: t.match(/^\d+/)?.[0] ? `${t.match(/^\d+/)![0]}` : t.length > 14 ? "—" : t, title: t } : null; }
    return null;
  };

  // Moving a step along its row.
  const onMove = (e: React.PointerEvent) => {
    if (drag) setDrag({ ...drag, dx: (e.clientX - drag.sx) / view.k, moved: drag.moved || Math.abs(e.clientX - drag.sx) > 4 });
    else if (pan) setView({ ...view, x: pan.ox + e.clientX - pan.sx, y: pan.oy + e.clientY - pan.sy });
  };
  const onUp = () => {
    if (pan) setPan(null);
    if (!drag) return;
    const b = g.blocks.find((x) => x.id === drag.id); const dd = drag; setDrag(null);
    if (!b || !dd.moved || !b.key) return;
    const row = C.rowSteps(g, b.path).filter((x) => x.id !== b.id);
    const mid = b.x + dd.dx + b.w / 2;
    const i = row.filter((x) => x.x + x.w / 2 < mid).length;
    const was = C.rowSteps(g, b.path).findIndex((x) => x.id === b.id);
    if (i === was) return;
    const to = i === 0 ? (row[0] ? { before: row[0].key } : null) : { after: row[i - 1]!.key };
    if (to) edit({ op: "move", key: b.key, ...to });
  };

  const [onLabel, setOnLabel] = useState<string | null>(null);   // a split's path picked in its panel
  const place = C.placeFor(g, sel, onLabel ?? undefined);
  const afterName = selB ? (selB.kind === "start" ? "Start" : selB.kind === "if" ? g.blocks.find((x) => x.id === `do:${selB.key}`)?.title : selB.title) : (g.blocks.filter((b) => b.kind === "do" || b.kind === "split").sort((a, b) => a.order - b.order).at(-1)?.title ?? "Start");
  const add = async (item: C.MenuItem, text?: string, fields?: Record<string, any>) => {
    if ((item.ask && text === undefined) || (item.form && !fields)) { setAsk({ item, text: "", fields: formDefaults(item, spec, place.after, d) }); return; }
    const ok = await edit({ op: "add", item: item.id, ...place, text, ...(fields ? { fields } : {}) }, (s) => {
      // Open the new step.
      const before = new Set(spec.columns.map((c) => c.key));
      const k = s.columns.find((c) => !before.has(c.key))?.key;
      setSel(k ? (s.columns.find((c) => c.key === k)?.kind === "branch" ? `split:${k}` : `do:${k}`) : s.destinations.length > spec.destinations.length ? `dest:${s.destinations.length - 1}` : null);
    });
    if (ok) { setMenu(false); setAsk(null); }
  };
  const hasSeq = spec.destinations.some((x) => x.type === "sequencer");
  const items = C.MENU.filter((m) => !(m.dest && hasSeq && (m.id === "dest_instantly" || m.id === "dest_smartlead")));
  const onPath = place.route?.length ? ` · ${place.route.map((l) => l.labels.join(" or ")).join(" › ")}` : g.splits.length && place.after && spec.columns.findIndex((c) => c.key === place.after) >= Math.min(...g.blocks.filter((x) => x.kind === "split").map((x) => x.order)) ? " · everyone" : "";
  const pos = (b: C.Block) => (drag?.id === b.id ? b.x + drag.dx : b.x);
  const byId = (id: string) => g.blocks.find((b) => b.id === id);
  const skipHeight = 46;

  return (
    <div className={`pc-wrap obc ${selB ? "open" : ""}`}>
      <div ref={can} className={`pc-can ${pan ? "panning" : ""}`} onPointerMove={onMove} onPointerUp={onUp} onPointerLeave={onUp}
        onPointerDown={(e) => { if (e.target === e.currentTarget || (e.target as HTMLElement).classList.contains("pc-layer")) { setSel(null); setMenu(false); setPan({ sx: e.clientX, sy: e.clientY, ox: view.x, oy: view.y }); } }}
        onWheel={(e) => { if (e.ctrlKey || e.metaKey) setView({ ...view, k: Math.max(0.4, Math.min(1.6, view.k * (e.deltaY > 0 ? 0.92 : 1.08))) }); else setView({ ...view, x: view.x - e.deltaX, y: view.y - e.deltaY }); }}>
        <div className="pc-layer" style={{ transform: `translate(${view.x}px,${view.y}px) scale(${view.k})` }}>
          <svg width="4000" height="3000" style={{ overflow: "visible" }}>
            {g.edges.map((e) => { const a = byId(e.from), b = byId(e.to); if (!a || !b) return null;
              const ax = pos(a) + a.w, ay = a.y + C.BLOCK_H / 2, bx = pos(b), by = b.y + C.BLOCK_H / 2;
              if (e.kind === "skip") { const top = Math.min(a.y, b.y) - skipHeight + 20; return <path key={e.id} className="pc-e obc-skip" d={`M${pos(a) + a.w / 2},${a.y} C${pos(a) + a.w / 2},${top} ${bx + b.w / 2},${top} ${bx + b.w / 2},${b.y}`} />; }
              return <path key={e.id} d={curve(ax, ay, bx, by)} className={`pc-e ${sel && (e.from === sel || e.to === sel) ? "on" : ""}`} />; })}
          </svg>
          {g.edges.map((e) => { const a = byId(e.from), b = byId(e.to); if (!a || !b) return null;
            if (e.kind === "skip") return <span key={e.id} className="pc-lab n obc-lab" style={{ left: (pos(a) + a.w / 2 + pos(b) + b.w / 2) / 2 - 30, top: Math.min(a.y, b.y) - skipHeight + 12 }} title="When the check isn't met, the row skips this step and goes on">else skip</span>;
            if (e.kind === "path") { const byBranch: Record<string, number> = (a.key && run?.summary?.by_branch?.[a.key]) || {}; const cnt = e.label!.split(" · ").reduce((s, l) => s + (byBranch[l] ?? 0), 0);
              // On the line, just before the path's first block (above the line where it leaves, if that's straight on).
              const near = b.y === a.y && pos(b) - (pos(a) + a.w) < 200;
              return <span key={e.id} className="pc-lab y obc-lab" style={near ? { left: pos(a) + a.w + 10, top: a.y + C.BLOCK_H / 2 - 24 } : { left: pos(b) - 8, top: b.y + C.BLOCK_H / 2 - 24, transform: "translateX(-100%)" }} title={`Rows sorted as ${e.label}${run ? ` · ${cnt} last run` : ""}`}>{e.label}{run && Object.keys(byBranch).length ? <span className="dim"> · {cnt}</span> : null}</span>; }
            if (e.kind === "yes") return <span key={e.id} className="pc-lab y obc-lab" style={{ left: pos(a) + a.w + 24, top: a.y + C.BLOCK_H / 2 - 22 }}>yes</span>;
            return null; })}
          {g.blocks.map((b) => { const [gl, cls] = look(b); const c = badge(b); return (
            <div key={b.id} role="button" tabIndex={0} aria-label={`${b.title}: ${b.line}`} className={`pc-n obc-n ${b.kind === "if" || b.kind === "end" ? "obc-small" : ""} ${sel === b.id ? "sel" : ""} ${drag?.id === b.id && drag.moved ? "obc-drag" : ""}`}
              style={{ left: pos(b), top: b.y, width: b.w }}
              onClick={() => { if (!drag?.moved) { setSel(b.id); setMenu(false); setOnLabel(null); } }} onKeyDown={(e) => { if (e.key === "Enter") setSel(b.id); }}
              onPointerDown={(e) => { e.stopPropagation(); if (b.kind === "do" && canEdit) setDrag({ id: b.id, sx: e.clientX, dx: 0, moved: false }); }}
              title={b.kind === "do" && canEdit ? "Drag along the row to reorder" : undefined}>
              <div className="h"><i className={cls}>{gl}</i><b>{b.kind === "start" ? "Start" : b.title}</b>{c && <span className={`cn ${c.w ? "w" : ""}`} title={c.title}>{c.t}</span>}</div>
              <div className="d">{b.kind === "start" ? startLabel ?? C.startLine(spec, d.play.trigger) : b.line}</div>
              {b.kind !== "start" && <span className="pt l" />}
              {b.kind !== "end" && b.kind !== "dest" && <span className={`pt r ${b.kind === "if" ? "yes" : ""}`} style={{ top: C.BLOCK_H / 2 - 6 }} />}
            </div>); })}
        </div>
        {g.blocks.length === 1 && <div className="pc-empty" style={{ top: 140 }}><Empty icon="zap" title={canEdit ? "Add the first step" : "Steps appear here"} text={canEdit ? "+ Add step, top left." : build || !canStart ? "Answer the Assistant's questions on the right." : "Your GTM Engineers team adds them."} /></div>}
        {build && <div className="pc-add">
          <button className="btn small primary" disabled={!canEdit || busy} title={canEdit ? undefined : "Answer the Assistant's questions first"} onClick={() => { setMenu(!menu); setAsk(null); setOnLabel(null); }} aria-expanded={menu}>+ Add step</button>
          {!menu && canEdit && <span className="small dim">after {afterName}{onPath}</span>}
          {menu && <div className="pc-menu" role="menu">
            {ask ? (
              <div className="col" style={{ gap: 8, padding: 10 }}>
                <b className="small">{ask.item.label}</b>
                {ask.item.form ? <AskForm item={ask.item} values={ask.fields} set={(fields) => setAsk({ ...ask, fields })} spec={spec} after={place.after} d={d} /> : <>
                <label className="col small" style={{ gap: 4 }}><span className="dim">{ask.item.ask!.label}</span>
                  {ask.item.kind === "dest" ? <input autoFocus className="input" placeholder={ask.item.ask!.placeholder} value={ask.text} onChange={(e) => setAsk({ ...ask, text: e.target.value })} onKeyDown={(e) => { if (e.key === "Enter" && ask.text.trim()) add(ask.item, ask.text); }} />
                    : <textarea autoFocus className="input" rows={3} placeholder={ask.item.ask!.placeholder} value={ask.text} onChange={(e) => setAsk({ ...ask, text: e.target.value })} />}
                </label>
                {ask.item.kind !== "dest" && <span className="tiny dim">Use {"{{"}column{"}}"} for a value from the row</span>}
                </>}
                {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
                <div className="row" style={{ justifyContent: "flex-end", gap: 6 }}><button className="btn small ghost" onClick={() => { setAsk(null); setErr(null); }}>Back</button>
                  <button className="btn small primary" disabled={busy || (ask.item.form ? !formReady(ask.item, ask.fields) : !ask.text.trim())} onClick={() => (ask.item.form ? add(ask.item, undefined, ask.fields) : add(ask.item, ask.text))}>Add step</button></div>
              </div>
            ) : <>
              {GROUPS.map((gr) => { const list = items.filter((m) => m.group === gr); return list.length ? <div key={gr}><div className="pc-mh">{gr}</div>{list.map((m) => { const fake = { kind: m.kind === "dest" ? "dest" : m.kind === "branch" ? "split" : "do", step: { kind: m.kind } } as any; const [gl, cls] = look(fake);
                return <button key={m.id} className="pc-mi" disabled={busy} onClick={() => add(m)}><i className={cls}>{gl}</i><span><b>{m.label}</b><span>{m.line}</span></span></button>; })}</div> : null; })}
              <div className="tiny dim" style={{ padding: "6px 10px 2px" }}>Adds it after {afterName}{onPath}</div>
            </>}
          </div>}
        </div>}
        <span className={`pc-note ${err && !ask ? "obc-err" : ""}`}>{err && !ask ? err : d.play.version && !d.changed ? `v${d.play.version} is live · a change starts a draft` : d.play.version ? `Draft of v${d.play.version + 1} · runs live once you publish` : "Draft · saved as you go · nothing runs until you publish"}</span>
        <div className="pc-tools">
          <button onClick={() => setView({ ...view, k: Math.max(0.4, view.k - 0.1) })} aria-label="Zoom out">−</button><span>{Math.round(view.k * 100)}%</span><button onClick={() => setView({ ...view, k: Math.min(1.6, view.k + 0.1) })} aria-label="Zoom in">+</button>
          <button onClick={() => fit()}>Fit</button><button title="Lay the play out again and fit it" onClick={() => { setSel(null); fit(); }}>Tidy up</button>
        </div>
      </div>
      {selB && <BlockPanel key={selB.id + JSON.stringify(selB.cond ?? "")} b={selB} g={g} spec={spec} d={d} canEdit={canEdit} canStart={canStart} busy={busy} edit={edit} err={err} close={() => setSel(null)} addOn={canEdit ? (l) => { setOnLabel(l); setAsk(null); setMenu(true); } : undefined} onAsk={onAsk ? (t) => { setSel(null); onAsk(t); } : undefined} />}
    </div>
  );
}

function CondField({ spec, keyFor, value, onSave, busy, label = "Only run if" }: { spec: PlaySpec; keyFor: string | null; value: string; onSave: (v: string | null) => void; busy: boolean; label?: string }) {
  const choices = C.condChoices(spec, keyFor ?? "__end");
  const known = choices.some(([v]) => v === value);
  const [own, setOwn] = useState(!known);
  const [raw, setRaw] = useState(value);
  const named = spec.columns.map((c) => ({ key: c.key, name: c.name }));
  return (
    <div className="f"><span>{label}</span>
      <select className="input" value={own ? "__own" : value} disabled={busy} onChange={(e) => { if (e.target.value === "__own") setOwn(true); else { setOwn(false); setRaw(e.target.value); onSave(e.target.value || null); } }} aria-label={label}>
        {choices.map(([v, l]) => <option key={v} value={v}>{l}</option>)}<option value="__own">Write a formula…</option>
      </select>
      {own && <>
        <input className="input mono small" aria-label="Formula" placeholder="{{fit.verdict}} === 'keep'" value={raw} onChange={(e) => setRaw(e.target.value)} />
        <div className="spread"><span className="tiny dim">{raw.trim() ? C.condWords(raw, named) : "Runs for every row"}</span><button className="btn small" disabled={busy || raw === value} onClick={() => onSave(raw.trim() || null)}>Save condition</button></div>
      </>}
    </div>
  );
}

function BlockPanel({ b, g, spec, d, canEdit, canStart, busy, edit, err, close, onAsk, addOn }: { b: C.Block; g: C.Graph; spec: PlaySpec; d: CanvasData; canEdit: boolean; canStart: boolean; busy: boolean; edit: (e: any) => Promise<boolean>; err: string | null; close: () => void; onAsk?: (text: string) => void; addOn?: (label: string) => void }) {
  const [gl, cls] = look(b);
  const col = b.key ? spec.columns.find((c) => c.key === b.key) : undefined;
  const textField = col?.kind === "ai" ? "prompt" : col?.kind === "research" || col?.kind === "judge" ? "question" : col?.kind === "formula" && !col.config?.merge ? "expr" : null;
  const [name, setName] = useState(col?.name ?? "");
  const [text, setText] = useState(textField ? String(col?.config?.[textField] ?? "") : "");
  const table = d.canvas?.table_id;
  const per10 = b.key ? d.canvas?.test_credits?.[b.key] : undefined;
  const c = b.key ? d.canvas?.counts?.[b.key] : undefined;
  // The step's own part of the condition (the path's part stays as it is).
  const ownCond = (cond?: string) => C.condSplit(cond, (b.route ?? []).map((l) => l.key)).own;
  const withLane = (own: string | null) => C.onRoute(g, b.route, col?.run_condition ?? b.cond, own);
  const title = b.kind === "start" ? "Start" : b.kind === "if" ? "If" : b.title;
  return (
    <div className="pc-panel">
      <header><i className={cls}>{gl}</i><b>{title}</b><span className="grow" style={{ flex: 1 }} /><button className="btn ghost small" onClick={close} aria-label="Close">✕</button></header>
      <div className="in">
        {b.kind === "start" && <StartFields spec={spec} d={d} canEdit={canEdit} canStart={canStart} busy={busy} edit={edit} onAsk={onAsk} />}
        {(b.kind === "do" || b.kind === "split") && col && (<>
          <div className="small dim" style={{ marginTop: -4 }}>{C.fillsLine(col)}{b.lane ? ` · on ${b.lane.join(" · ")}` : ""}</div>
          <label className="f"><span>Name</span><input className="input" value={name} disabled={!canEdit || busy} onChange={(e) => setName(e.target.value)} onBlur={() => { if (name.trim() && name !== col.name) edit({ op: "patch", key: col.key, name }); }} /></label>
          {textField && <label className="f"><span>{col.kind === "ai" ? "What your Claude writes" : col.kind === "formula" ? "Formula" : col.kind === "judge" ? "The check" : "Question"}</span>
            <textarea className={`input ${col.kind === "formula" ? "mono" : ""}`} rows={col.kind === "formula" ? 2 : 4} value={text} disabled={!canEdit || busy} onChange={(e) => setText(e.target.value)} />
            {text !== String(col.config?.[textField] ?? "") && <button className="btn small" style={{ alignSelf: "flex-end" }} disabled={busy || !text.trim()} onClick={() => edit({ op: "patch", key: col.key, text })}>Save</button>}</label>}
          {b.kind === "split" ? <SplitFields k={col.key} col={col} spec={spec} busy={busy} canEdit={canEdit} edit={edit} addOn={addOn} counts={(d.runs.find((r) => r.table_id)?.summary?.by_branch ?? {})[col.key]} />
            : canEdit && <CondField spec={spec} keyFor={col.key} value={ownCond(col.run_condition)} busy={busy} onSave={(v) => edit({ op: "cond", key: col.key, cond: withLane(v) })} />}
          {per10 ? <div className="small" title="At most this; rows skipped by a condition and lookups that find nothing cost nothing">At most {cents(per10)} for 10 rows</div> : col.kind === "ai" ? <div className="small dim">Runs on your own Claude · free</div> : null}
          {c && <div className="f"><span>Last {d.runs.find((r) => r.table_id)?.test ? "test" : "run"}</span><div className="small">{[`${c.done ?? 0} got a value`, c.skipped && `${c.skipped} skipped`, c.no_result && `${c.no_result} not found`, c.on_hold && `${c.on_hold} on hold`, c.error && `${c.error} errors`].filter(Boolean).join(" · ")}</div>
            {table && <Link className="btn small" style={{ alignSelf: "flex-start" }} href={`/outbound/t/${table}#col-${col.key}`}>Open in table</Link>}</div>}
        </>)}
        {b.kind === "if" && col && (<>
          <div className="small">{b.line}</div>
          <div className="small dim">Rows that don&apos;t meet it skip <b>{col.name}</b> and go on.</div>
          {canEdit && <CondField spec={spec} keyFor={col.key} value={ownCond(col.run_condition)} busy={busy} onSave={(v) => edit({ op: "cond", key: col.key, cond: withLane(v) })} />}
          {c && <div className="small">{Object.values(c).reduce((a, x) => a + x, 0) - (c.skipped ?? 0)} yes · {c.skipped ?? 0} skipped</div>}
        </>)}
        {b.kind === "dest" && b.dest !== undefined && (<>
          <div className="small dim" style={{ marginTop: -4 }}>{b.destSpec?.type === "sequencer" ? "You review every message before it's sent." : b.destSpec?.type === "crm" ? "Each person, with what the play found." : b.destSpec?.type === "slack" ? "One message per run, with the rows that match." : "Each matching row as JSON."}</div>
          {canEdit && b.destSpec?.type !== "sequencer" && <CondField label="Only when" spec={spec} keyFor={null} value={ownCond(b.cond)} busy={busy} onSave={(v) => edit({ op: "dest_when", index: b.dest!, cond: withLane(v) })} />}
          {(() => { const t = (d.runs.find((r) => r.table_id)?.summary?.destinations ?? []).find((x: any) => x.label === b.destSpec?.label)?.text; return t ? <div className="f"><span>Last run</span><div className="small">{t}</div></div> : null; })()}
        </>)}
        {b.kind === "end" && <div className="small">Rows sorted as {b.labels?.join(" or ")} stop here. They stay in Accounts. Select this and + Add step to give them steps.</div>}
        {err && <div className="small" style={{ color: "var(--er)" }}>{err}</div>}
      </div>
      <footer>
        {canEdit && (b.kind === "do" || b.kind === "split") && b.key && <button className="btn ghost small" disabled={busy} onClick={async () => { if (await edit({ op: "remove", key: b.key })) close(); }}>Remove step</button>}
        {canEdit && b.kind === "if" && b.key && <button className="btn ghost small" disabled={busy} onClick={() => edit({ op: "cond", key: b.key, cond: withLane(null) })}>Remove condition</button>}
        {canEdit && b.kind === "dest" && <button className="btn ghost small" disabled={busy} onClick={async () => { if (await edit({ op: "remove_dest", index: b.dest })) close(); }}>Remove</button>}
        <span className="grow" style={{ flex: 1 }} />
      </footer>
    </div>
  );
}

function SplitFields({ k, col, spec, busy, canEdit, edit, counts, addOn }: { k: string; col: any; spec: PlaySpec; busy: boolean; canEdit: boolean; edit: (e: any) => Promise<boolean>; counts?: Record<string, number>; addOn?: (label: string) => void }) {
  const [rules, setRules] = useState<{ label: string; when: string }[]>(col.config?.rules ?? []);
  const [other, setOther] = useState<string>(col.config?.else ?? "Other");
  const named = spec.columns.map((c) => ({ key: c.key, name: c.name }));
  const dirty = JSON.stringify(rules) !== JSON.stringify(col.config?.rules ?? []) || other !== (col.config?.else ?? "");
  const onPath = addOn && <div className="f"><span>Add a step on</span><div className="chips" style={{ flexWrap: "wrap" }}>{C.splitLabels(col).map((l) => <button key={l} disabled={busy || dirty} title={dirty ? "Save the paths first" : `+ Add step on the ${l} path`} onClick={() => addOn(l)}>{l}</button>)}</div></div>;
  if (col.config?.ai) return <><div className="small dim">Your Claude sorts each row into {col.config.ai.labels?.join(", ")}.</div>{onPath}</>;
  return (<>
    <div className="f"><span>Paths <span className="dim" style={{ fontWeight: 400 }}>· first match wins</span></span>
      {rules.map((r, i) => (
        <div key={i} className="obc-rule">
          <div className="row" style={{ gap: 6 }}><input className="input" aria-label="Path name" value={r.label} disabled={!canEdit} onChange={(e) => setRules(rules.map((x, j) => (j === i ? { ...x, label: e.target.value } : x)))} />
            {counts?.[r.label] !== undefined && <span className="tiny dim" style={{ whiteSpace: "nowrap" }}>{counts[r.label]} last run</span>}
            {canEdit && rules.length > 1 && <button className="linkx" aria-label="Remove path" onClick={() => setRules(rules.filter((_, j) => j !== i))}>✕</button>}</div>
          <input className="input mono small" aria-label="When" value={r.when} disabled={!canEdit} onChange={(e) => setRules(rules.map((x, j) => (j === i ? { ...x, when: e.target.value } : x)))} />
          <span className="tiny dim">When {C.condWords(r.when, named) || "…"}</span>
        </div>))}
      <div className="row" style={{ gap: 6 }}><span className="small dim" style={{ whiteSpace: "nowrap" }}>Everything else</span><input className="input" aria-label="Everything else" value={other} disabled={!canEdit} onChange={(e) => setOther(e.target.value)} />{counts?.[other] !== undefined && <span className="tiny dim" style={{ whiteSpace: "nowrap" }}>{counts[other]} last run</span>}</div>
      {canEdit && <div className="spread"><button className="btn small ghost" onClick={() => setRules([...rules, { label: `Path ${rules.length + 2}`, when: "" }])}>+ Add path</button>
        {dirty && <button className="btn small" disabled={busy} onClick={() => edit({ op: "split", key: k, rules, other })}>Save paths</button>}</div>}
    </div>
    {onPath}
  </>);
}

function StartFields({ spec, d, canEdit, canStart, busy, edit, onAsk }: { spec: PlaySpec; d: CanvasData; canEdit: boolean; canStart: boolean; busy: boolean; edit: (e: any) => Promise<boolean>; onAsk?: (text: string) => void }) {
  const t = d.play.trigger ?? { type: "manual" };
  const src: any = spec.source;
  const s = src?.type === "search" ? src.search ?? {} : null;
  const [name, setName] = useState(d.play.name);
  const [kw, setKw] = useState((s?.keywords ?? []).join(", "));
  const [lim, setLim] = useState(String(src?.limit ?? 25));
  const chips = (opts: [string, string][], v: string, on: (v: string) => void, dis?: (v: string) => boolean, ok = canEdit) => <div className="chips">{opts.map(([k, l]) => <button key={k} className={v === k ? "on" : ""} disabled={!ok || busy || dis?.(k)} onClick={() => on(k)}>{l}</button>)}</div>;
  const segs = d.canvas?.segments ?? [];
  const setTrigger = (o: any) => edit({ op: "start", trigger: { ...o } });
  return (<>
    <label className="f"><span>Play name</span><input className="input" value={name} disabled={!canEdit || busy} onChange={(e) => setName(e.target.value)} onBlur={() => { if (name.trim() && name !== d.play.name) edit({ op: "start", name }); }} /></label>
    {!spec.columns.length && d.play.template === "custom" && <div className="f"><span>Each row is</span>{chips([["company", "A company"], ["person", "A person"]], spec.entity, (v) => edit({ op: "start", entity: v }))}</div>}
    <div className="f"><span>Where rows come from</span><div className="small">{C.startLine(spec, { type: t.type } as any).split(" · ")[0]}</div>
      {src?.type === "engagers" && <div className="small dim">{(src.accounts ?? []).length} accounts watched · {(src.kinds ?? []).join(" and ")}s</div>}
      {s && <>
        <input className="input" aria-label="Keywords" placeholder="Industry" value={kw} disabled={!canEdit || busy} onChange={(e) => setKw(e.target.value)} onBlur={() => { if (kw !== (s.keywords ?? []).join(", ")) edit({ op: "start", search: { keywords: kw.split(",").map((x: string) => x.trim()) } }); }} />
        <div className="small dim">{[s.employees_min !== undefined && `${s.employees_min}–${s.employees_max >= 100000 ? "any" : s.employees_max} employees`, s.countries?.join(", ")].filter(Boolean).join(" · ")}</div>
        <label className="spread small"><span className="dim">Companies per run</span><input className="input" type="number" min={1} style={{ width: 80, textAlign: "right" }} value={lim} disabled={!canEdit || busy} onChange={(e) => setLim(e.target.value)} onBlur={() => { if (Number(lim) && Number(lim) !== (src.limit ?? 25)) edit({ op: "start", search: { limit: Number(lim) } }); }} /></label>
      </>}
    </div>
    <div className="f"><span>When it runs</span>
      {chips([["manual", "By hand"], ["schedule", "On a schedule"], ["csv", "CSV upload"], ["webhook", "When a form is filled or a meeting is booked"], ["segment", "Over a segment"]], t.type, (v) => setTrigger({ type: v, ...(v === "segment" ? { segment_id: t.segment_id ?? segs[0]?.id } : {}) }),
        (v) => (src?.type === "search" && ["csv", "webhook", "segment"].includes(v)) || (v === "segment" && !segs.length && !t.segment_id) || src?.type === "engagers", canStart)}
      {(t.type === "schedule" || t.type === "segment") && chips([["daily", "Daily"], ["weekly", "Weekly"], ["monthly", "Monthly"]], t.every ?? "", (v) => setTrigger({ ...t, every: v }), () => src?.type === "engagers", canStart)}
      {t.type === "segment" && <select className="input" value={t.segment_id ?? ""} disabled={!canStart || busy} onChange={(e) => setTrigger({ ...t, segment_id: e.target.value })} aria-label="Segment">{segs.map((x) => <option key={x.id} value={x.id}>{x.name} · {x.count}</option>)}</select>}
      {t.type === "segment" && <label className="row small" style={{ gap: 6 }}><input type="checkbox" checked={!!t.only_new} disabled={!canStart || busy} onChange={() => setTrigger({ ...t, only_new: !t.only_new })} />Only new members</label>}
      {t.type === "webhook" && <div className="row" style={{ gap: 6 }}><input aria-label="Webhook address" className="input mono small" readOnly value={d.webhook_url} /><button className="btn small" onClick={() => navigator.clipboard.writeText(d.webhook_url).catch(() => {})}>Copy URL</button></div>}
      {t.type === "segment" && d.segment && <Link className="tiny" href="/outbound/people" title="Open the segment">{d.segment.name}</Link>}
      <span className="tiny dim">{d.play.status === "live" && d.play.next_run_at && (t.type === "schedule" || t.type === "segment") ? `Next run ${new Date(d.play.next_run_at).toLocaleString("en-US", { weekday: "short", hour: "numeric", minute: "2-digit" })} · ` : ""}{d.play.status === "live" ? "Changes run live once you publish them" : "Runs live once you publish"}</span>
    </div>
    <label className="row small" style={{ gap: 6 }} title="Companies and people it finds are kept in Accounts and People"><input type="checkbox" checked={!!spec.writeback} disabled={!canEdit || busy} onChange={() => edit({ op: "start", writeback: !spec.writeback })} />Save what it finds to Accounts and People</label>
    {onAsk && <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={() => onAsk("Change when this play runs: ")}>Change with Assistant</button>}
  </>);
}

// ---- The fields a step asks for before it's added (lookups and actions: the table's own fields) ---------------------------
const shown = (f: C.AskField, v: Record<string, any>) => !f.when || v[f.when[0]] === f.when[1];
function fieldOptions(f: C.AskField, v: Record<string, any>, spec: PlaySpec, after: string | null | undefined, d: CanvasData): [string, string][] {
  const tables = d.canvas?.tables ?? [];
  if (f.type === "tables") return [...(f.options ?? []), ...tables.map((t) => [t.id, t.name] as [string, string])];
  if (f.type === "tablecol") return [...(f.options ?? []), ...(tables.find((t) => t.id === v[f.of ?? "table_id"])?.columns ?? []).map((c) => [c.key, c.name] as [string, string])];
  if (f.type === "input" || f.type === "columns") return C.inputsBefore(spec, after).map((o) => [o.value, o.label]);
  return f.options ?? [];
}
function formDefaults(item: C.MenuItem, spec: PlaySpec, after: string | null | undefined, d: CanvasData): Record<string, any> {
  const v: Record<string, any> = {};
  for (const f of item.form ?? []) {
    if (f.type === "columns") { v[f.key] = []; continue; }
    if (f.type === "text" || f.type === "long") { v[f.key] = ""; continue; }
    const opts = fieldOptions(f, v, spec, after, d);
    v[f.key] = f.type === "input" ? (opts.find(([k]) => /^(domain|email|linkedin)$/.test(k))?.[0] ?? opts[0]?.[0] ?? "") : opts[0]?.[0] ?? "";
  }
  // A lookup: match the same column there when it has one.
  if (item.id === "link") { const t = (d.canvas?.tables ?? []).find((x) => x.id === v.table_id); v.there = t?.columns.find((c) => c.key === String(v.match).split(".")[0])?.key ?? t?.columns[0]?.key ?? ""; }
  return v;
}
function formReady(item: C.MenuItem, v: Record<string, any>) {
  return (item.form ?? []).every((f) => f.optional || !shown(f, v) || (Array.isArray(v[f.key]) ? v[f.key].length > 0 : String(v[f.key] ?? "").trim() !== ""));
}
function AskForm({ item, values, set, spec, after, d }: { item: C.MenuItem; values: Record<string, any>; set: (v: Record<string, any>) => void; spec: PlaySpec; after: string | null | undefined; d: CanvasData }) {
  const change = (k: string, x: any) => {
    const next = { ...values, [k]: x };
    // Another table picked: its columns start again.
    for (const f of item.form ?? []) if (f.type === "tablecol" && f.of === k) next[f.key] = fieldOptions(f, next, spec, after, d)[0]?.[0] ?? "";
    set(next);
  };
  return (<>
    {(item.form ?? []).filter((f) => shown(f, values)).map((f) => {
      const opts = fieldOptions(f, values, spec, after, d);
      return (
        <label key={f.key} className="col small" style={{ gap: 4 }}><span className="dim">{f.label}{f.optional ? " · optional" : ""}</span>
          {f.type === "text" ? <input className="input" placeholder={f.placeholder} value={values[f.key] ?? ""} onChange={(e) => change(f.key, e.target.value)} />
            : f.type === "long" ? <textarea className="input" rows={3} placeholder={f.placeholder} value={values[f.key] ?? ""} onChange={(e) => change(f.key, e.target.value)} />
            : f.type === "columns" ? <div className="chips" style={{ flexWrap: "wrap" }}>{opts.map(([k, l]) => { const on = (values[f.key] ?? []).includes(k); return <button type="button" key={k} className={on ? "on" : ""} onClick={() => change(f.key, on ? values[f.key].filter((x: string) => x !== k) : [...(values[f.key] ?? []), k])}>{l}</button>; })}</div>
            : opts.length ? <select className="input" value={values[f.key] ?? ""} onChange={(e) => change(f.key, e.target.value)}>{opts.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
            : <span className="tiny dim">{f.type === "tables" || f.type === "tablecol" ? "No tables yet. Make one in Tables first" : "Nothing to pick yet"}</span>}
        </label>);
    })}
    {item.form?.some((f) => f.type === "long") && <span className="tiny dim">Use {"{{"}column{"}}"} for a value from the row</span>}
  </>);
}
