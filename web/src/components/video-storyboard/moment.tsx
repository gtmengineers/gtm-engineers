"use client";
// Video editor: the panel for one moment (its words, effect, sound and what to tell Claude).
import { type V2View, shownText, label, type AltView, NAMES, CAT_OF, kindName, withText, clock, soundName, suggest, Seg } from "./shared";
import type { Board, Shot, Piece } from "@/video/v2/kit";
import { type Effect, preview } from "@/components/video-effects";
import { useState, useEffect } from "react";
import { picksFor } from "@/video/v2/picks";
import { FxCredit } from "@/components/video-fx-credit";

// ── This moment: Claude's picks drawn on your video, all effects, the words, cutting and fixing, asking Claude ──────
export function MomentPanel({ view, board, k, all, frame, showAll, onShowAll, updating, onEdit, onClaude, onCut, onFix, onAnimate, onStyle, onAlt, sounds }: { view: V2View; board: Board; k: number; all: Effect[]; frame: (k: number) => string; onAlt: (id: string, title: string) => void;
  showAll: boolean; onShowAll: (v: boolean) => void; updating?: string; onEdit: (s: Shot, what: string) => void; onClaude: (text: string, remember: boolean, what: string) => void;
  onCut: (r: [number, number][], n: number) => void; onFix: (i: number, w: string) => void; onAnimate: () => void; onStyle: (id: string, name: string) => void; sounds: { at: number; name: string; src: string }[] }) {
  const sh = board.shots[k]; const line = view.lines[k]?.text ?? "";
  const words = (view.words ?? []).slice(sh.from, sh.to + 1);
  const st = shownText(sh);
  const [txt, setTxt] = useState(st?.text ?? "");
  const [ask, setAsk] = useState("");
  const [remember, setRemember] = useState(false);
  const [mode, setMode] = useState<"" | "fix" | "cut">("");
  const [fixI, setFixI] = useState<number | null>(null);
  const [fixW, setFixW] = useState("");
  const [cutSet, setCutSet] = useState<Set<number>>(new Set());
  const [q, setQ] = useState("");
  const [more, setMore] = useState(false);
  const [playing, setPlaying] = useState<number | null>(null);
  const firstAt = sh.pieces.find((p) => "at" in p && p.kind !== "grade") as (Piece & { at: number }) | undefined;
  const have = new Set(view.previews ?? []);
  const mine = (id: string) => (have.has(`b${k}-${id}`) ? `/api/video/${view.job.id}/preview/_prev/b${k}-${id}.jpg` : null);
  const nowName = label(sh, all);
  const pickIds = picksFor(sh, line);
  // Claude's own other ways for this line; the built-in looks only until they're ready.
  const alts = ((view.alts ?? {})[k] ?? []) as AltView[];
  const go = (id: string) => {
    if (id === "you") return onEdit({ ...sh, stage: "full", pieces: sh.pieces.filter((p) => p.kind === "grade"), role: "story", note: "Just you here." }, "just you");
    if (id === "colour") return onEdit({ ...sh, stage: "isolate" }, "you on your brand color");
    const e = all.find((x) => x.id === id); if (!e) return;
    // Straight away, with this line's own words (no wait for Claude); change the words below if you like.
    onStyle(id, e.name);
    onShowAll(false);
  };
  const tile = (id: string, extra?: string) => {
    const e = all.find((x) => x.id === id); const nm = id === "now" ? nowName : NAMES[id]?.name ?? e?.name ?? id; const pv = e ? preview(e) : null;
    const img = id === "now" ? frame(k) : mine(id) ?? (id === "you" || id === "colour" ? frame(k) : pv?.poster);
    return (
      <button key={id} className={`dr-tile ${nm === nowName ? "on" : ""}`} onClick={() => nm !== nowName && go(id)} title={NAMES[id]?.hint ?? e?.hint}>
        <span className="pic">{img ? <img src={img} alt="" loading="lazy" /> : <span className="none" />}{!mine(id) && !["you", "colour", "now"].includes(id) && <em>{view.previewWorking ? "Drawing yours…" : "Example"}</em>}</span>
        <b>{nm}</b>{extra && <small>{extra}</small>}
      </button>);
  };
  // Previews on this line for what's on screen (the picks, or the whole gallery's first rows).
  const groups = ["Text on screen", "Numbers", "Images & video", "More styles"] as const;
  const listed = all.filter((e) => !q || (e.name + " " + e.hint).toLowerCase().includes(q.toLowerCase()));
  const wanted = (showAll ? [...pickIds, ...listed.slice(0, 10).map((e) => e.id)] : pickIds).filter((id) => !have.has(`b${k}-${id}`));
  const wantKey = wanted.join(",");
  useEffect(() => {
    if (!wantKey) return;
    void fetch(`/api/video/${view.job.id}/v2`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "previews", beat: k, ids: wantKey.split(",").slice(0, 10) }) }).catch(() => {});
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [k, wantKey]);

  if (showAll) return (
    <div className="dr-panel">
      <button className="dr-back" onClick={() => onShowAll(false)}>← This moment</button>
      <h2 className="dr-q">“{line}”</h2>
      <input className="sb2-field" placeholder="Search effects: “a number”, “my screenshot”, “funny”" value={q} onChange={(e) => setQ(e.target.value)} autoFocus />
      {!q && <><span className="dr-lab">Fits what you say here</span><div className="dr-tiles">{pickIds.map((id) => tile(id))}</div>
        <span className="dr-lab">Animation</span><button className="dr-anim" onClick={() => { onAnimate(); onShowAll(false); }}><span className="ic">✦</span><span><b>Make a full-screen animation for this line</b><small>Claude draws it in your brand · about 2–4 minutes</small></span></button></>}
      {groups.map((g) => { const items = listed.filter((e) => (g === "More styles" ? !CAT_OF[e.id] || CAT_OF[e.id] === "No graphics" : CAT_OF[e.id] === g)); return items.length ? (
        <div key={g}><span className="dr-lab">{g} · {items.length}</span><div className="dr-tiles">{items.map((e) => tile(e.id))}</div></div>) : null; })}
      {!listed.length && <span className="vx-mute">No effect matches. Describe it to Claude instead, under “Ask Claude”.</span>}
      <FxCredit />
    </div>);

  return (
    <div className="dr-panel">
      <div><span className="dr-lab">This moment · {k + 1}</span>
        {mode === "fix" ? (
          <p className="dr-q dr-words">{words.map((w, i) => fixI === sh.from + i
            ? <form key={i} className="dr-fixf" onSubmit={(e) => { e.preventDefault(); if (fixW.trim() && fixW.trim() !== w.w) onFix(sh.from + i, fixW.trim()); setFixI(null); setMode(""); }}><input autoFocus value={fixW} onChange={(e) => setFixW(e.target.value)} aria-label={`Fix “${w.w}”`} /><button className="vx-export">Save</button></form>
            : <button key={i} onClick={() => { setFixI(sh.from + i); setFixW(w.w); }}>{w.w}</button>)}</p>)
        : mode === "cut" ? (
          <p className="dr-q dr-words">{words.map((w, i) => { const gi = sh.from + i; return <button key={i} className={cutSet.has(gi) ? "cut" : ""} onClick={() => setCutSet((x) => { const n = new Set(x); if (n.has(gi)) n.delete(gi); else n.add(gi); return n; })}>{w.w}</button>; })}</p>)
        : <h2 className="dr-q">“{line}”</h2>}
        {mode === "fix" && <span className="vx-mute">Click the word that's wrong, type it right, press Save.</span>}
        {mode === "cut" && <div className="dr-cutbar"><span className="vx-mute">{cutSet.size ? `${cutSet.size} word${cutSet.size > 1 ? "s" : ""} marked` : "Click the words to remove"}</span>
          <button className="vx-ghost" onClick={() => setCutSet(new Set(words.map((_, i) => sh.from + i)))}>The whole line</button>
          <button className="vx-export" disabled={!cutSet.size} onClick={() => { const r = [...cutSet].sort((a, b) => a - b).map((i) => [i, i] as [number, number]); onCut(r, r.length); setMode(""); setCutSet(new Set()); }}>Remove {cutSet.size || ""}</button>
          <button className="vx-ghost" onClick={() => { setMode(""); setCutSet(new Set()); }}>Cancel</button></div>}
        {!mode && <div className="dr-wordacts"><button onClick={() => setMode("fix")}>Fix a word</button><button onClick={() => setMode("cut")}>Remove words</button></div>}
      </div>
      {updating && <div className="dr-busy"><i />{updating === "Updating" ? "Drawing it on your video · a few seconds" : updating === "Removing" ? "Removing the words · about a minute" : `Claude is making “${updating}” · about a minute`}</div>}

      <div className="dr-blk"><span className="dr-lab">Try another effect</span>
        <div className="dr-tiles">{tile("now", "Now")}{alts.length ? <>{alts.map((a) => (
          <button key={a.id} className="dr-tile" onClick={() => onAlt(a.id, a.title)} title={a.why}>
            <span className="pic">{mine(a.id) ? <img src={mine(a.id)!} alt="" loading="lazy" /> : <span className="none" />}{!mine(a.id) && <em>Drawing yours…</em>}</span>
            <b>{a.title}</b></button>))}{kindName(sh) !== "Just you" && tile("you")}</> : pickIds.map((id) => tile(id))}</div>
        <div className="dr-links"><button className="dr-link" onClick={() => onShowAll(true)}>See all {all.length} effects</button>
          {!/^anim-/.test((sh.pieces.find((p) => p.kind === "use") as { name?: string } | undefined)?.name ?? "") && <button className="dr-link" onClick={onAnimate} title="Claude draws a full-screen animation for this line in your brand · about 2–4 minutes">✦ Make a full-screen animation</button>}</div>
        <FxCredit /></div>

      {st && <div className="dr-blk"><span className="dr-lab">Words on screen</span>
        <div className="dr-row"><input className="sb2-field" value={txt} onChange={(e) => setTxt(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && txt.trim() && txt !== st.text) onEdit(withText(sh, st.p, txt.trim()), `words “${txt.trim()}”`); }} />
          {txt !== st.text && txt.trim() && <button className="vx-export" onClick={() => onEdit(withText(sh, st.p, txt.trim()), `words “${txt.trim()}”`)}>Use</button>}</div></div>}
      {firstAt && words.length > 0 && <div className="dr-blk"><span className="dr-lab">Appears when you say</span>
        <div className="sb2-words">{words.map((w, i) => <button key={i} className={sh.from + i === firstAt.at ? "land" : ""} onClick={() => onEdit({ ...sh, pieces: sh.pieces.map((p) => (p === firstAt ? { ...p, at: sh.from + i } as Piece : p)) }, `appears on “${w.w}”`)}>{w.w}</button>)}</div></div>}

      <div className="dr-blk"><span className="dr-lab">Sound effects here</span>
        {sounds.length ? <div className="dr-sfx">{sounds.map((x, i) => (
          <button key={i} className={playing === i ? "on" : ""} onClick={() => { const a = new Audio(`/api/video/${view.job.id}/preview/${x.src}`); setPlaying(i); a.onended = () => setPlaying(null); void a.play().catch(() => setPlaying(null)); }} title={`Play · at ${clock(x.at)} in the video`}>{playing === i ? "■" : "▶"} {soundName(x.name)}<small>at {clock(x.at)}</small></button>))}</div>
          : <span className="vx-mute">None on this moment.</span>}</div>

      <form className="dr-ask" onSubmit={(e) => { e.preventDefault(); const t = ask.trim(); if (t) { onClaude(t, remember, "your change"); setAsk(""); } }}>
        <span className="dr-lab">Or tell Claude what you want here</span>
        <div className="dr-chips">{suggest(sh, line, all).map((x) => <button type="button" key={x} onClick={() => onClaude(x, false, x)}>{x}</button>)}</div>
        <div className="dr-row"><input className="sb2-field" placeholder="Say it in your own words" value={ask} onChange={(e) => setAsk(e.target.value)} /><button className="vx-export" type="submit" disabled={!ask.trim()}>Send</button></div>
        <label className="dr-rem"><input type="checkbox" checked={remember} onChange={(e) => setRemember(e.target.checked)} /> Save this instruction for future videos</label>
        <span className="vx-mute">Claude redraws this moment in about a minute. Keep watching meanwhile.</span>
      </form>

      <button className="dr-more" onClick={() => setMore(!more)}>{more ? "▾" : "▸"} Camera, captions and sound for this moment</button>
      {more && <div className="ve-moregrid">
        <Seg label="How close" value={{ wide: "As filmed", mid: "A little closer", close: "Close", tight: "Very close" }[sh.angle ?? "wide"]} options={["As filmed", "A little closer", "Close", "Very close"]} onPick={(v) => onEdit({ ...sh, angle: ({ "As filmed": "wide", "A little closer": "mid", Close: "close", "Very close": "tight" } as const)[v as "Close"] }, `framing ${v.toLowerCase()}`)} />
        <Seg label="Camera" value={sh.camera === "punch" ? "Quick zoom" : sh.camera === "push" ? "Slow zoom" : "Still"} options={["Still", "Slow zoom", "Quick zoom"]} onPick={(v) => onEdit({ ...sh, camera: v === "Still" ? undefined : v === "Slow zoom" ? "push" : "punch", ...(v === "Quick zoom" && firstAt ? { punchAt: firstAt.at } : {}) }, `camera ${v.toLowerCase()}`)} />
        {k > 0 && <Seg label="From the moment before" value={{ blur: "Blur", whip: "Swipe", dip: "Fade", cut: "Straight cut" }[sh.transition ?? "cut"]} options={["Straight cut", "Blur", "Swipe", "Fade"]} onPick={(v) => onEdit({ ...sh, transition: ({ "Straight cut": "cut", Blur: "blur", Swipe: "whip", Fade: "dip" } as const)[v as "Blur"] }, `${v.toLowerCase()} in`)} />}
        <Seg label="Captions" value={sh.captions === false ? "Off" : "On"} options={["On", "Off"]} onPick={(v) => onEdit({ ...sh, captions: v === "On" }, `captions ${v.toLowerCase()}`)} />
        <Seg label="Sound effects" value={/^none$/i.test(sh.sound ?? "") ? "Off" : /softer/.test(sh.sound ?? "") ? "Softer" : "On"} options={["On", "Softer", "Off"]} onPick={(v) => onEdit({ ...sh, sound: v === "Off" ? "none" : v === "Softer" ? `${(sh.sound ?? "").replace(/^none$/i, "")} (softer, one sound only)`.trim() : sh.sound?.replace(/ \(softer, one sound only\)$/, "").replace(/^none$/i, "") }, `sound ${v.toLowerCase()}`)} />
        <button className="vx-ghost" onClick={() => onEdit({ ...sh, locked: !sh.locked }, sh.locked ? "unlocked" : "locked")}>{sh.locked ? "Let Claude change this moment again" : "Keep this moment as it is when Claude changes others"}</button>
      </div>}
    </div>
  );
}
