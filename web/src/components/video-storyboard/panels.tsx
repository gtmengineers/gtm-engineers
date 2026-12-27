"use client";
// Video editor: the Script panel, Ready to post, the hook picker and the lightbox of Claude's other ways to show a line.
import { type V2View, type AltView, shownText, KIND_OF_ALT, withText, label, kindName } from "./shared";
import { useState, useRef, useEffect } from "react";
import type { Board, Shot } from "@/video/v2/kit";
import { useCredits } from "@/components/credits";
import type { Effect } from "@/components/video-effects";
import { cents } from "@/lib/money";

// ── The storyboard's big view of one moment: the picture now, the other looks for it (drawn on your video), words ──
type ScriptData = { words: { i: number; w: string; s: number; e: number; why?: string }[]; struck: number[]; removed: { s: number; e: number; sound: boolean }[]; keepGaps: [number, number][]; tight: string };

/** The Script: the whole recording as text. Struck words and the pauses, breaths and
 *  "um"s that were taken out are all visible; click to cut or bring back, hear any cut, then apply. The storyboard keeps
 *  its moments (the words are re-timed, no new plan). */
export function ScriptPanel({ view, onClose, onApply }: { view: V2View; onClose: () => void; onApply: (body: Record<string, unknown>) => void }) {
  const sc = view.script as ScriptData | null | undefined;
  const [struck, setStruck] = useState<Set<number>>(new Set(sc?.struck ?? []));
  const key = (g: { s: number; e: number }) => `${g.s}-${g.e}`;
  const [keep, setKeep] = useState<Set<string>>(new Set());
  const [kept, setKept] = useState<[number, number][]>(sc?.keepGaps ?? []);
  const [tight, setTight] = useState(sc?.tight ?? "natural");
  const audio = useRef<HTMLAudioElement | null>(null);
  const [hearing, setHearing] = useState("");
  useEffect(() => { const k = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); }; window.addEventListener("keydown", k); return () => { window.removeEventListener("keydown", k); audio.current?.pause(); }; }, [onClose]);
  if (!sc) return null;
  const hear = (a: number, b: number, k: string) => {
    const el = audio.current ?? (audio.current = new Audio(`/api/video/${view.job.id}/file?f=clean`));
    el.pause(); el.currentTime = Math.max(0, a - 0.25); setHearing(k);
    const stop = () => { if (el.currentTime >= b + 0.25) { el.pause(); setHearing(""); el.removeEventListener("timeupdate", stop); } };
    el.addEventListener("timeupdate", stop); void el.play().catch(() => setHearing(""));
  };
  // Words and cuts in the order they happen in the recording; a new line after each sentence.
  type Tok = { t: number; word?: ScriptData["words"][number]; gap?: { s: number; e: number; sound: boolean } };
  const gaps = sc.removed.filter((g) => g.sound || g.e - g.s >= 0.2);
  const toks: Tok[] = [...sc.words.map((w) => ({ t: w.s, word: w })), ...gaps.map((g) => ({ t: g.s, gap: g }))].sort((a, b) => a.t - b.t);
  const before = new Set(sc.struck);
  const changes = [...struck].filter((i) => !before.has(i)).length + [...before].filter((i) => !struck.has(i)).length + keep.size + (kept.length !== sc.keepGaps.length ? 1 : 0) + (tight !== sc.tight ? 1 : 0);
  const out = sc.words.filter((w) => struck.has(w.i)).length;
  return (
    <div className="rp" role="dialog" aria-label="Script">
      <div className="rp-box sc-box">
        <div className="lb-top"><h2>Script</h2><button className="btn" onClick={onClose}>Close</button></div>
        <div className="vn-tight" role="radiogroup" aria-label="Pauses and breaths"><span>Pauses and breaths</span>
          {([["tight", "Tight"], ["natural", "Natural"], ["breaths", "Keep them"]] as const).map(([k, t]) => <button key={k} role="radio" aria-checked={tight === k} className={tight === k ? "on" : ""} onClick={() => setTight(k)}>{t}</button>)}
          <small>Click a word to cut it or bring it back. ✂ marks a pause or a breath that was taken out: ▶ to hear it, click to keep it.</small></div>
        <div className="sc-text">
          {toks.map((tk, n) => {
            if (tk.word) {
              const w = tk.word, off = struck.has(w.i);
              return <span key={`w${w.i}`} className={`sc-w ${off ? "off" : ""}`} title={off ? (w.why === "retake" ? "Taken out: said again just after · click to bring back" : w.why === "filler" ? "Taken out: a filler · click to bring back" : "Cut · click to bring back") : "Click to cut"}
                onClick={() => { const nx = new Set(struck); if (off) nx.delete(w.i); else nx.add(w.i); setStruck(nx); }}>{w.w}{/[.?!]$/.test(w.w) && <br />}</span>;
            }
            const g = tk.gap!, k = key(g), on = keep.has(k) || kept.some(([a, b]) => a === g.s && b === g.e);
            const label = g.sound ? "breath / um" : `${(g.e - g.s).toFixed(1)} s pause`;
            return <span key={`g${n}`} className={`sc-gap ${on ? "on" : ""} ${g.sound ? "snd" : ""}`}>
              <button className="sc-hear" onClick={() => hear(g.s, g.e, k)} aria-label={`Hear the ${label}`}>{hearing === k ? "■" : "▶"}</button>
              <button onClick={() => { const nx = new Set(keep); const was = kept.some(([a, b]) => a === g.s && b === g.e); if (was) setKept(kept.filter(([a, b]) => !(a === g.s && b === g.e))); else if (nx.has(k)) nx.delete(k); else nx.add(k); setKeep(nx); }}
                title={on ? "Kept · click to cut it again" : "Taken out · click to keep it"}>{on ? "↩ " : "✂ "}{label}</button></span>;
          })}
        </div>
        <div className="sc-foot"><span className="small dim">{out} word{out === 1 ? "" : "s"} out · {changes ? `${changes} change${changes === 1 ? "" : "s"}` : "no changes"}</span>
          <button className="lb-use" disabled={!changes} onClick={() => {
            const keepGaps = [...kept, ...gaps.filter((g) => keep.has(key(g))).map((g) => [g.s, g.e] as [number, number])];
            onApply({ action: "script", struck: [...struck], keepGaps, tight }); onClose(); }}>Apply · about a minute</button></div>
      </div>
    </div>);
}

/** Everything a post needs, in one place: the video in 9:16 and 4:5, the captions file, the cover,
 *  other hook versions to test, and the post text, all ready for Instagram and LinkedIn. */
export function ReadyToPost({ view, board, frame, onClose, onAct }: { view: V2View; board: Board; frame: (k: number) => string; onClose: () => void; onAct: (body: Record<string, unknown>, done?: string) => void }) {
  const ex = view.exports; const id = view.job.id;
  const file = (f: string) => `/api/video/${id}/file?f=${f}`;
  const [pickCover, setPickCover] = useState(false);
  const [sel, setSel] = useState<string[]>([]);
  const [copied, setCopied] = useState("");
  const [tplName, setTplName] = useState(""); const [tplDone, setTplDone] = useState(""); const [tplErr, setTplErr] = useState("");
  const copy = (k: string, t: string) => { void navigator.clipboard?.writeText(t).then(() => { setCopied(k); setTimeout(() => setCopied(""), 1500); }).catch(() => {}); };
  useEffect(() => { const key = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); }; window.addEventListener("keydown", key); return () => window.removeEventListener("keydown", key); }, [onClose]);
  const hooks = ((view.alts ?? {})[0] ?? []) as AltView[];
  const sh0 = board.shots[0];
  const others = hooks.filter((h) => !(h.shot && h.shot.stage === sh0?.stage && JSON.stringify(h.shot.pieces) === JSON.stringify(sh0?.pieces)));
  const made = ex?.hooks ?? [];
  const dl = (f: string, label: string, ok = true) => ok ? <a className="lb-use rp-dl" href={`${file(f)}&download=1`} download>{label}</a> : <span className="rp-wait">Being made…</span>;
  return (
    <div className="rp" role="dialog" aria-label="Download and post">
      <div className="rp-box">
        <div className="lb-top"><h2>Ready to post</h2><button className="btn" onClick={onClose}>Close</button></div>

        <section className="rp-sec"><span className="dr-lab">Your video</span>
          <div className="rp-row"><span className="rp-shape s916" /><span className="rp-txt"><b>9:16 · Instagram Reels, TikTok, LinkedIn</b><small>1080×1920. Text and captions stay clear of each app&rsquo;s buttons.</small></span>{dl("draft", "Download")}</div>
          <div className="rp-row"><span className="rp-shape s45" /><span className="rp-txt"><b>4:5 · LinkedIn feed, Instagram feed</b><small>1080×1350. Takes the most room in the LinkedIn feed.</small></span>{dl("feed", "Download", !!ex?.feed)}</div>
          <div className="rp-row"><span className="rp-shape srt">CC</span><span className="rp-txt"><b>Captions file (SRT) · for LinkedIn</b><small>Captions are already on your video. Add this file only to the version without them, or for search.</small></span>{dl("srt", "Download", !!ex?.srt)}</div>
        </section>

        <section className="rp-sec"><span className="dr-lab">Cover</span>
          <div className="rp-cover">
            <span className="rp-coverpic">{ex?.cover ? <img src={`${file("cover")}&v=${ex.coverBeat}-${ex.coverV ?? 0}`} alt="Cover" /> : <i>Being made…</i>}<span className="rp-grid" title="What Instagram's 3:4 grid shows" /></span>
            <span className="rp-txt"><b>Moment {(ex?.coverBeat ?? 0) + 1}</b><small>The dashed box is what Instagram&rsquo;s profile grid shows (3:4).</small>
              <span className="rp-btns"><button className="btn" onClick={() => setPickCover(!pickCover)}>{pickCover ? "Done" : "Change cover"}</button>{dl("cover", "Download cover", !!ex?.cover)}</span></span>
          </div>
          {pickCover && <div className="rp-strip">{board.shots.map((_, k) => <button key={k} className={k === ex?.coverBeat ? "on" : ""} onClick={() => onAct({ action: "cover", beat: k }, `Cover: moment ${k + 1}`)}><img src={frame(k)} alt={`Moment ${k + 1}`} /><span>{k + 1}</span></button>)}</div>}
        </section>

        <section className="rp-sec"><span className="dr-lab">Test your hook</span>
          <p className="rp-p">Post the same video with another hook and see which one holds people. Pick up to 3.</p>
          {made.length > 0 && made.map((h) => <div key={h.id} className="rp-row"><span className="rp-shape s916" /><span className="rp-txt"><b>{h.title}</b><small>{h.ready ? "Ready" : ex?.hooksWorking === h.id ? "Being made · a few minutes" : "Waiting its turn"}</small></span>
            {h.ready ? <span className="rp-btns">{dl(`hook-${h.id}`, "9:16")}{dl(`hook-${h.id}-feed`, "4:5")}</span> : <span className="rp-wait">…</span>}</div>)}
          {!ex?.hooksWorking && <>
            <div className="rp-hooks">{others.filter((h) => !made.some((m) => m.id === h.id)).map((h) => (
              <label key={h.id} className={sel.includes(h.id) ? "on" : ""}><input type="checkbox" checked={sel.includes(h.id)} disabled={!sel.includes(h.id) && sel.length >= 3} onChange={(e) => setSel(e.target.checked ? [...sel, h.id] : sel.filter((x) => x !== h.id))} />{h.title}</label>))}</div>
            <button className="lb-use" disabled={!sel.length} onClick={() => { onAct({ action: "hookversions", ids: sel }, `Making ${sel.length} hook version${sel.length > 1 ? "s" : ""} · a few minutes each`); setSel([]); }}>Make {sel.length || ""} hook version{sel.length === 1 ? "" : "s"}</button>
          </>}
        </section>

        <section className="rp-sec"><span className="dr-lab">Use this look again</span>
          {tplDone ? <p className="rp-p">✓ Saved as “{tplDone}”. It&rsquo;s first in step 1 for your next video.</p>
            : <form className="vk-saveform" onSubmit={async (e) => { e.preventDefault(); setTplErr("");
                const r = await fetch("/api/video/templates", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "save", kind: "video", videoId: id, name: tplName }) });
                const d = await r.json().catch(() => ({})); if (r.ok) setTplDone(tplName.trim()); else setTplErr(d.error ?? "Couldn't save it"); }}>
                <input className="sb2-field" maxLength={40} placeholder="Name it, e.g. Founder tips" value={tplName} onChange={(e) => setTplName(e.target.value)} aria-label="Template name" />
                <button className="lb-use" disabled={!tplName.trim()}>Save as a template</button>{tplErr && <span className="hk-err">{tplErr}</span>}</form>}
        </section>

        <section className="rp-sec"><span className="dr-lab">The post</span>
          {ex?.post?.linkedin ? <>
            <div className="rp-post"><b>LinkedIn</b><textarea readOnly value={ex.post.linkedin} rows={6} /><button className="btn" onClick={() => copy("li", ex.post!.linkedin)}>{copied === "li" ? "Copied" : "Copy"}</button></div>
            <div className="rp-post"><b>Instagram</b><textarea readOnly value={`${ex.post.instagram}\n\n${ex.post.hashtags.join(" ")}`} rows={4} /><button className="btn" onClick={() => copy("ig", `${ex.post!.instagram}\n\n${ex.post!.hashtags.join(" ")}`)}>{copied === "ig" ? "Copied" : "Copy"}</button></div>
            <button className="dr-link" disabled={!!ex.post.working} onClick={() => onAct({ action: "post" }, "Claude is rewriting your post")}>{ex.post.working ? "Rewriting…" : "↻ Write it again"}</button>
          </> : <button className="lb-use" disabled={!!ex?.post?.working} onClick={() => onAct({ action: "post" }, "Claude is writing your post")}>{ex?.post?.working ? "Claude is writing your post…" : "Write my post"}</button>}
        </section>
      </div>
    </div>);
}

/** The hook picker: Claude's hook directions side by side at the top of the
 *  storyboard, each drawn on your video; one click uses it. */
export function HookPicker({ view, board, frame, updating, onUse, onAct, onSave }: { view: V2View; board: Board; frame: (k: number) => string; updating?: string; onUse: (h: AltView) => void; onAct: (body: Record<string, unknown>, done: string) => void; onSave: (body: Record<string, unknown>) => Promise<void> }) {
  const [editing, setEditing] = useState<{ id: string; text: string; err?: string; saving?: boolean } | null>(null);
  const [own, setOwn] = useState("");
  const [hover, setHover] = useState<string | null>(null);
  const hw = view.hooksWorking;
  const me = useCredits(); const picPrice = me?.numbers ? me.prices?.["creatives.video_hook_picture"] : undefined;
  const hooks = (((view.alts ?? {})[0] ?? []) as AltView[]).filter((h) => h.hook);
  const have = new Set(view.previews ?? []);
  const pic = (id: string) => (have.has(`b0-${id}`) ? `/api/video/${view.job.id}/preview/_prev/b0-${id}.jpg` : null);
  const sh = board.shots[0];
  const same = (h: AltView) => !!h.shot && h.shot.stage === sh?.stage && JSON.stringify(h.shot.pieces) === JSON.stringify(sh?.pieces);
  const [picked, setPicked] = useState<string | null>(null);
  useEffect(() => { if (!updating) setPicked(null); }, [updating]);
  if (!hooks.length || !sh) return null;
  const nowId = picked ?? hooks.find(same)?.id ?? "";
  const card = (h: AltView) => {
    const on = nowId === h.id, src = pic(h.id) ?? (same(h) ? frame(0) : null);
    const words = h.shot ? shownText(h.shot) : null, ed = editing?.id === h.id ? editing : null;
    return (
      <div key={h.id} className={`hk ${on ? "on" : ""}`}>
        <span className="hk-pic" onMouseEnter={() => setHover(h.id)} onMouseLeave={() => setHover(null)}>{src ? <img src={src} alt="" /> : <i>Drawing…</i>}
          {hover === h.id && (view.hookClips ?? []).includes(h.id) && <video className="hk-clip" src={`/api/video/${view.job.id}/preview/_prev/hc-${h.id}.mp4`} autoPlay muted loop playsInline />}
          {(view.hookClips ?? []).includes(h.id) && hover !== h.id && <span className="hk-play" aria-hidden="true">▶</span>}
          {on && updating && <span className="lb-saving">Saving…</span>}</span>
        <span className={`lb-tag ${on ? "now" : ""}`}>{on ? `✓ Your hook · ${KIND_OF_ALT[h.kind] ?? h.kind}` : KIND_OF_ALT[h.kind] ?? h.kind}</span>
        <b title={h.title}>{h.title}</b>{h.why && <small>{h.why}</small>}
        {words && (ed ? <form className="hk-edit" onSubmit={async (e) => {
            e.preventDefault(); const t = ed.text.trim(); if (!t || t === words.text) { setEditing(null); return; }
            setEditing({ ...ed, saving: true, err: undefined });
            try { await onSave({ action: "hookedit", alt: h.id, shot: withText(h.shot!, words.p, t) }); setEditing(null); }
            catch (x) { setEditing({ ...ed, saving: false, err: (x as Error).message.replace(/^[^:]*?behind word "[^"]*" is longer than 10 letters.*/i, "A word behind your head fits 10 letters at most; try a shorter one.") }); } }}>
            <input className="sb2-field" value={ed.text} autoFocus onChange={(e) => setEditing({ id: h.id, text: e.target.value })} aria-label="Hook words" maxLength={60} /><button className="lb-use" disabled={ed.saving}>{ed.saving ? "Saving…" : "Save"}</button>
            {ed.err && <span className="hk-err">{ed.err}</span>}
            <button type="button" className="dr-link" onClick={() => setEditing(null)}>Cancel</button></form>
          : <button className="dr-link hk-editlink" onClick={() => setEditing({ id: h.id, text: words.text })}>Edit words</button>)}
        {!on && <button className="lb-use" disabled={!!updating} onClick={(e) => { e.currentTarget.blur(); setPicked(h.id); onUse(h); }}>Use this hook</button>}
      </div>);
  };
  return (
    <section className="hks" aria-label="Your hook">
      <div className="hks-head"><span className="dr-lab">Your hook · the first second decides if they watch</span>
        <span className="hks-acts">
          <button className="dr-link" disabled={!!hw} onClick={() => onAct({ action: "hookpic" }, "Claude is making a picture hook")} title="Claude designs a picture that shows the idea; GPT Image makes it, about a minute">{hw === "picture" ? "Making a picture hook…" : `✦ Hook with an AI picture${picPrice ? ` · ${cents(picPrice)}` : ""}`}</button>
          <button className="dr-link" disabled={!!hw} onClick={() => onAct({ action: "hookmore" }, "Claude is writing 3 more hooks")}>{hw === "more" ? "Claude is writing 3 more…" : "↻ 3 more hooks"}</button></span></div>
      {view.hooksError && !hw && <div className="hk-err hks-err">{view.hooksError}</div>}
      <div className="hks-row">
        {hooks.map(card)}
        <form className="hk hk-own" onSubmit={(e) => { e.preventDefault(); if (own.trim()) { onAct({ action: "hookown", text: own.trim() }, "Claude is making your hook"); setOwn(""); } }}>
          <span className="hk-pic hk-ownpic"><i>{hw === "own" ? "Claude is making your hook…" : "Your own hook"}</i></span>
          <b>Write your own</b><small>Your opening line or an idea; Claude builds it.</small>
          <textarea className="sb2-field" rows={2} maxLength={200} placeholder="e.g. Stop hiding from the camera" value={own} onChange={(e) => setOwn(e.target.value)} aria-label="Your own hook" />
          <button className="lb-use" disabled={!own.trim() || !!hw}>Make this hook</button>
        </form>
      </div>
    </section>);
}

export function Lightbox({ view, board, k, all, frame, updating, version, onClose, onGo, onStyle, onAlt, onBack, onEdit, onClaude }: { view: V2View; board: Board; k: number; all: Effect[]; frame: (k: number) => string; updating?: string; version: number;
  onClose: () => void; onGo: (d: number) => void; onStyle: (id: string, name: string) => void; onAlt: (id: string, title: string) => void; onBack: (v: number) => void; onEdit: (s: Shot, what: string) => void; onClaude: (text: string) => void }) {
  const sh = board.shots[k]; const line = view.lines[k]?.text ?? "";
  const [ask, setAsk] = useState("");
  const have = new Set(view.previews ?? []);
  const mine = (id: string) => (have.has(`b${k}-${id}`) ? `/api/video/${view.job.id}/preview/_prev/b${k}-${id}.jpg` : null);
  // Claude's other ways for this line (designed after the storyboard), frozen while you're on this moment so a pick
  // doesn't reshuffle them. The way you came in with stays first; after a pick it reads "Before" and can come back.
  const altsNow = ((view.alts ?? {})[k] ?? []) as AltView[];
  const fixed = useRef<{ k: number; alts: AltView[]; src: string; title: string; kind: string; you: boolean; v: number } | null>(null);
  if (!fixed.current || fixed.current.k !== k) fixed.current = { k, alts: altsNow, src: frame(k), title: sh.note || label(sh, all), kind: kindName(sh), you: kindName(sh) !== "Just you", v: version };
  else if (!fixed.current.alts.length && altsNow.length) fixed.current = { ...fixed.current, alts: altsNow };
  const f0 = fixed.current;
  const st = shownText(sh);
  const [txt, setTxt] = useState(st?.text ?? "");
  useEffect(() => { setTxt(shownText(board.shots[k])?.text ?? ""); setAsk(""); }, [k, board]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => { if ((e.target as HTMLElement)?.tagName === "INPUT") return; if (e.key === "Escape") onClose(); if (e.key === "ArrowRight") onGo(1); if (e.key === "ArrowLeft") onGo(-1); };
    window.addEventListener("keydown", key); return () => window.removeEventListener("keydown", key);
  }, [onClose, onGo]);
  const want = [...f0.alts.map((a) => a.id), ...(f0.you ? ["you"] : [])].filter((id) => !have.has(`b${k}-${id}`)).join(",");
  useEffect(() => { if (want) void fetch(`/api/video/${view.job.id}/v2`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "previews", beat: k, ids: want.split(",") }) }).catch(() => {}); }, [k, want, view.job.id]);
  // What you picked here (shown at once, saved behind it); null = still the way you came in with.
  const [picked, setPicked] = useState<{ k: number; id: string } | null>(null);
  useEffect(() => { setPicked(null); }, [k]);
  const on = picked && picked.k === k ? picked.id : null;
  const big = on === "back" ? f0.src : on ? mine(on) || frame(k) : frame(k);
  const pick = (id: string, run: () => void) => { if (updating || on === id) return; setPicked({ k, id }); run(); };
  const row = (o: { id: string; src: string | null; kind: string; title: string; why?: string; now: boolean; act: () => void; actLabel: string; drawing?: boolean }) => (
    <div key={o.id} className={`lb-opt ${o.now ? "cur" : ""}`}>
      <span className="lb-othumb">{o.src ? <img src={o.src} alt="" /> : <i>{o.drawing ? "Drawing…" : ""}</i>}</span>
      <span className="lb-otxt"><span className={`lb-tag ${o.now ? "now" : ""}`}>{o.now ? `✓ Now · ${o.kind}` : o.kind}</span><b title={o.title}>{o.title}</b>{o.why && <small>{o.why}</small>}</span>
      {o.now ? (updating ? <span className="lb-osave">Saving…</span> : <span />) : <button className="lb-use" onClick={(e) => { e.currentTarget.blur(); o.act(); }} disabled={!!updating}>{o.actLabel}</button>}
    </div>);
  return (
    <div className="lb" role="dialog" aria-label={`Moment ${k + 1}`}>
      <button className="lb-x" onClick={onClose} aria-label="Close">×</button>
      <button className="lb-nav l" onClick={() => onGo(-1)} disabled={k === 0} aria-label="Previous moment">‹</button>
      <div className="lb-main">
        <div className="lb-now"><span className="lb-pic"><img src={big} alt="" />{updating && <span className="lb-saving">Saving…</span>}</span>
          <span className="lb-bar"><button onClick={() => onGo(-1)} disabled={k === 0}>‹ Previous</button><span className="lb-cap">Moment {k + 1} of {board.shots.length}</span><button onClick={() => onGo(1)} disabled={k === board.shots.length - 1}>Next ›</button></span></div>
        <div className="lb-side">
          <div className="lb-top"><h2>“{line}”</h2><button className="btn" onClick={onClose}>Close</button></div>
          <span className="dr-lab">Ways to show this line</span>
          <div className="lb-opts">
            {row({ id: "first", src: f0.src, kind: f0.kind, title: f0.title, why: on && on !== "back" ? "How it was" : undefined, now: !on || on === "back", act: () => pick("back", () => onBack(f0.v)), actLabel: "Back to this" })}
            {f0.alts.map((a) => row({ id: a.id, src: mine(a.id), drawing: true, kind: KIND_OF_ALT[a.kind] ?? a.kind, title: a.title, why: a.kind === "FULL SCREEN" ? `${a.why} Claude animates it when you pick it.`.trim() : a.why, now: on === a.id, act: () => pick(a.id, () => onAlt(a.id, a.title)), actLabel: "Use this" }))}
            {!f0.alts.length && view.altsWorking && <div className="lb-opt wait"><span className="lb-othumb"><i /></span><span className="lb-otxt"><b>Claude is designing other ways for this line…</b><small>A minute or two after your storyboard opens.</small></span><span /></div>}
            {f0.you && row({ id: "you", src: mine("you"), drawing: true, kind: "Just you", title: "Just you, clean captions", why: "Let the line breathe.", now: on === "you", act: () => pick("you", () => onStyle("you", "Just you")), actLabel: "Use this" })}
          </div>
          {st && <div className="dr-blk"><span className="dr-lab">Words on screen</span><div className="dr-row"><input className="sb2-field" value={txt} onChange={(e) => setTxt(e.target.value)} />
            {txt.trim() && txt !== st.text && <button className="vx-export" onClick={() => onEdit(withText(sh, st.p, txt.trim()), `words “${txt.trim()}”`)}>Use</button>}</div></div>}
          <form className="dr-row" onSubmit={(e) => { e.preventDefault(); if (ask.trim()) { onClaude(ask.trim()); setAsk(""); } }}>
            <input className="sb2-field" placeholder="Or tell Claude what you want here" value={ask} onChange={(e) => setAsk(e.target.value)} /><button className="vx-export" disabled={!ask.trim()}>Send</button></form>
          <span className="vx-mute">Tip: ← → move between moments, Esc closes</span>
        </div>
      </div>
      <button className="lb-nav r" onClick={() => onGo(1)} disabled={k === board.shots.length - 1} aria-label="Next moment">›</button>
    </div>
  );
}
