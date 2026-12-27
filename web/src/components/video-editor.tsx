"use client";
// Talking-head video screens 2 and 3: check the script (strike or fix words; retakes and filler
// sounds already struck), then check the draft (one row per sentence: what the video does there, the words on the
// graphic, pace, style, music), approve and download.
import { useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { PACES, type Pace } from "@/video/lib/pace";
import { STYLES } from "@/video/styles";
import { GRADE_LABEL, SHOT_LABEL, SOUND_LABEL, type FieldKey, type Grade, type Moment, type MomentChange, type PrepWord, type SceneKind, type SoundPick, type VideoJob, type VideoStatus } from "@/video/lib/jobtypes";
import type { JobView } from "@/pipeline/video/jobs";
import { MatchedPanel } from "@/components/video-recipe";

export const PACE_PICKS = (["fast", "medium", "relaxed"] as Pace[]).map((id) => ({
  id, label: PACES[id].label,
  hint: { fast: "Tight cuts, 2–3 word captions, a zoom every few seconds, more graphics.", medium: "Clean cuts, readable captions, a zoom on key lines, a graphic for big points.", relaxed: "Natural pauses kept, longer captions, gentle zooms, few graphics." }[id],
  where: { fast: "TikTok and Reels energy", medium: "Works everywhere", relaxed: "Calm LinkedIn thought leadership" }[id],
}));
const TOP = new Set(Object.keys(STYLES));
export const STYLE_PICKS = Object.values(STYLES).map((s) => ({ id: s.id, name: s.name.replace("Rail + ", ""), hint: s.hint, top: TOP.has(s.id) }));

export function stageLabel(s: VideoStatus): string {
  return { uploading: "Uploading", preparing: "Getting ready", script: "Check the script", planning: "Planning the shots", storyboard: "Check the storyboard", drafting: "Making the draft", draft: "Check the draft", reading: "Reading the reference", recipe: "Recipe ready", finding: "Finding the best moments", pick: "Pick clips", making: "Making clips", made: "Clips ready", failed: "Stopped" }[s.stage];
}

const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;
const ago = (iso: string) => { const s = (Date.now() - Date.parse(iso)) / 1000; return s < 90 ? "just now" : `${Math.round(s / 60)} min ago`; };

async function patch(id: string, body: unknown): Promise<JobView> {
  const r = await fetch(`/api/video/${id}`, { method: "PATCH", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const d = await r.json();
  if (!r.ok) throw new Error(d.error ?? "Couldn't save");
  return d;
}

export function Steps({ at }: { at: 2 | 3 | 4 | 5 }) {
  const names = ["Upload", "Pace and style", "Check script", "Storyboard", "Check draft"];
  return (
    <ol className="vidsteps" aria-label="Steps">
      {names.map((n, k) => <li key={n} className={k + 1 < at ? "done" : k + 1 === at ? "on" : ""}>{k + 1} {n}{k + 1 < at ? " ✓" : ""}</li>)}
    </ol>
  );
}

export function Working({ status }: { status: VideoStatus }) {
  return (
    <div className="card col" style={{ gap: 12, maxWidth: 560 }}>
      <b>{status.step ?? stageLabel(status)}</b>
      <div className="vidbar"><span style={{ width: `${Math.max(3, status.pct ?? 0)}%` }} /></div>
      <span className="small dim">{status.stage === "preparing" ? "Cleaning the voice and writing down what you said. About a minute." : status.stage === "planning" ? "Cutting and planning each shot. Nothing is rendered yet. Under a minute." : "Cutting, adding captions, zooms and graphics, then rendering. Usually 1–3 minutes."} You can leave this page.</span>
    </div>
  );
}

// ── Screen 2: the script ────────────────────────────────────────────────────────────────────────────────────────────
type Para = { t: number; words: PrepWord[] };
function paragraphs(words: PrepWord[]): Para[] {
  const out: Para[] = []; let cur: PrepWord[] = [];
  words.forEach((w, k) => {
    cur.push(w);
    const next = words[k + 1];
    if (!next || (/[.?!]$/.test(w.w) && (cur.length > 14 || next.s - w.e > 0.6)) || next.s - w.e > 1.2) { out.push({ t: cur[0].s, words: cur }); cur = []; }
  });
  return out;
}

export function ScriptView({ view, onChange }: { view: JobView; onChange: (v: JobView) => void }) {
  const { job, prep, status } = view;
  const words = prep?.words ?? [];
  const [struck, setStruck] = useState<Set<number>>(() => new Set(job.struck ?? words.filter((w) => w.why).map((w) => w.i)));
  const [fixes, setFixes] = useState<Record<string, string>>(job.fixes);
  const [history, setHistory] = useState<{ struck: Set<number>; fixes: Record<string, string> }[]>([]);
  const [open, setOpen] = useState<number | null>(null);
  const [draftText, setDraftText] = useState("");
  const [topic, setTopic] = useState(job.topic ?? "");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const player = useRef<HTMLVideoElement>(null);
  const paras = useMemo(() => paragraphs(words), [words]);
  const unsure = (w: PrepWord) => (w.p ?? 1) < 0.25 || /\d/.test(w.w);

  const remember = () => setHistory((h) => [...h.slice(-30), { struck: new Set(struck), fixes: { ...fixes } }]);
  const toggle = (ids: number[], on: boolean) => { remember(); const s = new Set(struck); ids.forEach((i) => (on ? s.add(i) : s.delete(i))); setStruck(s); setOpen(null); };
  const undo = () => { const h = history[history.length - 1]; if (!h) return; setStruck(h.struck); setFixes(h.fixes); setHistory(history.slice(0, -1)); };
  const seek = (t: number) => { const v = player.current; if (v) { v.currentTime = t; void v.play().catch(() => {}); } };
  // Length after the cut: the kept words plus the pauses the pace keeps between them.
  const keptW = words.filter((w) => !struck.has(w.i));
  const maxPause = PACES[job.pace]?.maxPause ?? 0.25;
  const keptSec = keptW.reduce((n, w, k) => n + (w.e - w.s) + (k ? Math.min(Math.max(0, w.s - keptW[k - 1].e), maxPause) : 0), 0) + 0.3;

  async function makeDraft(action: "plan" | "draft") {
    setBusy(true); setErr("");
    try { onChange(await patch(job.id, { changes: { struck: [...struck], fixes, topic }, action })); }
    catch (e) { setErr((e as Error).message); setBusy(false); }
  }

  return (
    <div className="col" style={{ gap: 18 }}>
      <div className="vidtwo">
        <article className="card col vidscript" aria-label="Script">
          <div className="row" style={{ justifyContent: "space-between", paddingBottom: 10, boxShadow: "0 1px 0 var(--line)" }}>
            <span className="small dim">Click a word to strike it or fix it. Struck words are cut from the video.</span>
            <button className="btn small" onClick={undo} disabled={!history.length}>Undo</button>
          </div>
          {paras.map((p) => {
            const retake = p.words.filter((w) => w.why === "retake");
            const retakeStruck = retake.length > 0 && retake.every((w) => struck.has(w.i));
            return (
              <div key={p.words[0].i}>
                <p className="vidpara">
                  <button className="vidtime" onClick={() => seek(p.t)} title="Play from here">{mmss(p.t)}</button>
                  {p.words.map((w) => {
                    const s = struck.has(w.i);
                    return (
                      <span key={w.i} className="vidwordwrap">
                        <button className={`vidword ${s ? "struck" : ""} ${!s && unsure(w) && !fixes[w.i] ? "unsure" : ""} ${open === w.i ? "open" : ""}`}
                          onClick={() => { setOpen(open === w.i ? null : w.i); setDraftText(fixes[w.i] ?? w.w); }}>{fixes[w.i] ?? w.w}</button>{" "}
                        {open === w.i && (
                          <span className="vidfix" role="dialog" aria-label="Fix word">
                            <input value={draftText} onChange={(e) => setDraftText(e.target.value)} aria-label="Word" autoFocus
                              onKeyDown={(e) => { if (e.key === "Enter") { remember(); setFixes({ ...fixes, [w.i]: draftText.trim() }); setOpen(null); } if (e.key === "Escape") setOpen(null); }} />
                            <button className="btn small primary" onClick={() => { remember(); setFixes({ ...fixes, [w.i]: draftText.trim() }); setOpen(null); }}>Save</button>
                            <button className="btn small danger" onClick={() => toggle([w.i], !s)}>{s ? "Keep" : "Strike"}</button>
                          </span>
                        )}
                      </span>
                    );
                  })}
                </p>
                {retakeStruck && <div className="vidnote">Said again later. We kept the last take. <button className="btn ghost small" onClick={() => toggle(retake.map((w) => w.i), false)}>Keep this one too</button></div>}
              </div>
            );
          })}
          {!words.length && <span className="dim">We couldn't hear any words in this clip.</span>}
        </article>

        <aside className="col" style={{ gap: 12 }}>
          <video ref={player} className="vidsmall" src={`/api/video/${job.id}/file?f=clean`} poster={`/api/video/${job.id}/file?f=thumb`} controls playsInline preload="none" />
          <section className="card col" style={{ gap: 8, padding: 16 }}>
            <h2 style={{ margin: 0 }}>Done for you</h2>
            <div className="vidkv"><span>Length</span><b>{mmss(status.stats?.before ?? prep?.duration ?? 0)} → about {mmss(keptSec)}</b></div>
            <div className="vidkv"><span>Retakes struck</span><b>{words.filter((w) => w.why === "retake" && struck.has(w.i)).length} words</b></div>
            <div className="vidkv"><span>Filler sounds</span><b>{words.filter((w) => w.why === "filler" && struck.has(w.i)).length}</b></div>
            <div className="vidkv"><span>Voice</span><b style={{ color: "var(--ok)" }}>Cleaned</b></div>
            {status.stats?.picture && <div className="vidkv"><span>Picture</span><b style={status.stats.picture.length ? { color: "var(--ok)" } : undefined}>{status.stats.picture.length ? status.stats.picture.join(", ").replace(/^./, (c) => c.toUpperCase()) : "Looked fine"}</b></div>}
          </section>
          <section className="card col" style={{ gap: 6, padding: 16 }}>
            <label className="small" htmlFor="vtopic"><b>What's it about?</b> <span className="dim">Optional, helps pick the graphics</span></label>
            <input id="vtopic" className="input" value={topic} onChange={(e) => setTopic(e.target.value)} placeholder="e.g. Why light matters more than the camera" maxLength={200} />
          </section>
          <section className="vidhint small"><b>Check names and numbers.</b> They become the words on screen. <mark>Highlighted</mark> words are ones we weren't sure of.</section>
        </aside>
      </div>
      <div className="row" style={{ gap: 14 }}>
        <button className="btn primary" onClick={() => makeDraft("plan")} disabled={busy || !words.some((w) => !struck.has(w.i))}>{busy ? "Starting…" : "Make the storyboard"}</button>
        <button className="btn ghost" onClick={() => makeDraft("draft")} disabled={busy || !words.some((w) => !struck.has(w.i))} title="Render straight away, without checking the shots first">Skip to draft</button>
        <span className="small dim">{err ? <span style={{ color: "var(--er)" }}>{err}</span> : "See every shot before anything renders."}</span>
      </div>
    </div>
  );
}

// ── The storyboard, "Change it", and the shot rows shared with the draft ───────────────────────────────
type Rows = Record<string, MomentChange | null>;
type Look = { pace?: Pace; style?: string; grade?: Grade; capScale?: number; music?: VideoJob["music"]; sfx?: boolean };
type View2 = JobView & { approved?: number };
const CAP_PICKS = [{ v: 0.8, l: "Smaller" }, { v: 1, l: "Normal" }, { v: 1.3, l: "Bigger" }, { v: 1.5, l: "Huge" }];
const GRADE_CSS: Record<Grade, string> = { natural: "none", warm: "sepia(.18) saturate(1.12) brightness(1.02)", moody: "brightness(.82) contrast(1.12) saturate(.7)" };
const CUSTOM_KINDS: SceneKind[] = ["tools", "comment", "videos", "follow"];

/** One sentence → changes (the customer's own Claude for anything beyond the plain ones), with the last change as chips. */
export function ChangeIt({ view, onChange, where }: { view: JobView; onChange: (v: JobView) => void; where: "storyboard" | "draft" }) {
  const { job } = view;
  const [text, setText] = useState("");
  const [busy, setBusy] = useState<"" | "change" | "undo">("");
  const [err, setErr] = useState("");
  async function send(body: unknown, kind: "change" | "undo") {
    setBusy(kind); setErr("");
    try {
      const r = await fetch(`/api/video/${job.id}/change`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
      const d = await r.json();
      if (!r.ok) throw new Error(d.error ?? "Couldn't change it");
      setText(""); onChange(d);
    } catch (e) { setErr((e as Error).message); }
    setBusy("");
  }
  return (
    <section className="card col vidchange" aria-label="Change it">
      <form className="row" style={{ gap: 8 }} onSubmit={(e) => { e.preventDefault(); if (text.trim()) void send({ text }, "change"); }}>
        <label htmlFor="vchange" style={{ fontWeight: 600 }}>Change it</label>
        <input id="vchange" className="input" style={{ flex: "1 1 320px", minWidth: 0 }} value={text} onChange={(e) => setText(e.target.value)} maxLength={500}
          placeholder={where === "storyboard" ? "e.g. tighter cut, bigger captions, make it moody" : "e.g. cross out Excel and DocuSign at 0:03, warmer"} />
        <button className="btn" type="submit" disabled={!!busy || !text.trim()} title="Your Claude changes the shots; plain asks (pace, captions, colors, music) work without it">
          {busy === "change" ? "Changing…" : where === "storyboard" ? "Change the storyboard" : "Change the draft"}</button>
      </form>
      {(err || job.said?.length || job.undo?.length) ? (
        <div className="row small" style={{ gap: 6 }}>
          {err ? <span style={{ color: "var(--er)" }}>{err}</span> : job.said?.length ? <>
            <span className="dim">Changed:</span>
            {job.said.map((s) => <span key={s} className="vidchip">{s}</span>)}
          </> : null}
          {!!job.undo?.length && <button className="btn ghost small" onClick={() => send({ undo: true }, "undo")} disabled={!!busy}>{busy === "undo" ? "Undoing…" : "Undo"}</button>}
        </div>
      ) : null}
    </section>
  );
}

/** Pace, captions, picture and caption size: the look controls on both screens. */
function LookControls({ job, look, setLook }: { job: VideoJob; look: Look; setLook: (l: Look) => void }) {
  const pace = look.pace ?? job.pace, style = look.style ?? job.style, grade = look.grade ?? job.grade ?? "natural", cap = look.capScale ?? job.capScale ?? 1;
  return (
    <div className="row" style={{ gap: 10, flexWrap: "wrap" }}>
      <div className="chips" role="group" aria-label="Pace">
        {PACE_PICKS.map((p) => <button key={p.id} className={pace === p.id ? "on" : ""} aria-pressed={pace === p.id} title={p.hint} onClick={() => setLook({ ...look, pace: p.id === job.pace ? undefined : p.id })}>{p.label}</button>)}
      </div>
      <label className="row small sub" style={{ gap: 6 }}>Captions
        <select className="input" style={{ width: "auto" }} value={style} onChange={(e) => setLook({ ...look, style: e.target.value === job.style ? undefined : e.target.value })}>
          {STYLE_PICKS.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
        </select>
      </label>
      <label className="row small sub" style={{ gap: 6 }}>Size
        <select className="input" style={{ width: "auto" }} value={String(CAP_PICKS.reduce((b, p) => (Math.abs(p.v - cap) < Math.abs(b.v - cap) ? p : b)).v)}
          onChange={(e) => { const v = Number(e.target.value); setLook({ ...look, capScale: v === (job.capScale ?? 1) ? undefined : v }); }}>
          {CAP_PICKS.map((p) => <option key={p.v} value={p.v}>{p.l}</option>)}
        </select>
      </label>
      <label className="row small sub" style={{ gap: 6 }}>Picture
        <select className="input" style={{ width: "auto" }} value={grade} onChange={(e) => setLook({ ...look, grade: e.target.value === (job.grade ?? "natural") ? undefined : e.target.value as Grade })}>
          {(Object.keys(GRADE_LABEL) as Grade[]).map((g) => <option key={g} value={g}>{GRADE_LABEL[g]}</option>)}
        </select>
      </label>
    </div>
  );
}

/** One row per sentence: the line, the words for its graphic, what's on screen, the sound. */
function ShotRows({ view, rows, setRows }: { view: View2; rows: Rows; setRows: (r: Rows) => void }) {
  const moments = view.moments ?? [];
  const of = (m: Moment): MomentChange => (rows[m.key] as MomentChange | undefined) ?? { type: m.type, ...m.fields, tools: m.tools, ok: m.ok, sound: m.sound };
  const set = (m: Moment, c: MomentChange) => setRows({ ...rows, [m.key]: c });
  const field = (m: Moment, c: MomentChange, k: FieldKey, label: string, w?: number) =>
    <input className="input small" style={w ? { width: w } : undefined} aria-label={label} placeholder={label} value={c[k] ?? ""} onChange={(e) => set(m, { ...c, [k]: e.target.value })} />;
  return (
    <section className="card vidmoments" aria-labelledby="shots-h">
      <div className="vidshot head">
        <h2 id="shots-h" style={{ margin: 0, gridColumn: "1 / 3" }}>Shots</h2>
        <span className="tiny dim">On screen</span>
        <span className="tiny dim">Sound</span>
      </div>
      {moments.map((m) => {
        const c = of(m);
        const changed = !!rows[m.key];
        return (
          <div key={m.key} className={`vidshot ${changed ? "changed" : ""}`}>
            <span className="tiny dim">{mmss(m.t)}</span>
            <span className="col small" style={{ gap: 6, minWidth: 0 }}>
              <span>&ldquo;{m.text}&rdquo;{m.zoom && <span className="vidtag" style={{ marginLeft: 6 }}>Zoom in</span>}</span>
              {c.type === "versus" && <span className="row" style={{ gap: 6 }}>{field(m, c, "left", "Left side")}<span className="dim">vs</span>{field(m, c, "right", "Right side")}</span>}
              {c.type === "headline" && field(m, c, "big", "Big words (from the line)")}
              {c.type === "stat" && <span className="row" style={{ gap: 6 }}>{field(m, c, "value", "Number", 90)}{field(m, c, "label", "Label")}</span>}
              {c.type === "tools" && <>
                <input className="input small" aria-label="Tools to cross out" placeholder="Tools to cross out, e.g. Excel, DocuSign, Email" value={(c.tools ?? []).join(", ")}
                  onChange={(e) => set(m, { ...c, tools: e.target.value.split(",").map((x) => x.trimStart()).slice(0, 4), ok: false })} />
                {(c.tools ?? []).some((x) => x.trim()) && <label className="row tiny" style={{ gap: 6, color: c.ok ? undefined : "var(--warn, #a85c06)" }}>
                  <input type="checkbox" checked={!!c.ok} onChange={(e) => set(m, { ...c, ok: e.target.checked })} />Names other companies. OK to show{!c.ok && " (stays on you until ticked)"}</label>}
              </>}
              {c.type === "comment" && <>{field(m, c, "text", "What they said (typed or pasted)")}{field(m, c, "who", "Who: a role, e.g. Head of Legal Ops")}</>}
              {c.type === "follow" && <span className="row" style={{ gap: 6 }}>{field(m, c, "name", "Name", 150)}{field(m, c, "line", "Line, e.g. Contract software")}</span>}
              {m.missing && !changed && c.type === m.type && (c.type !== "tools" || c.ok) && <span className="tiny" style={{ color: "var(--warn, #a85c06)" }}>Stays on you: needs its words, or more time before the next shot.</span>}
              {c.type === "videos" && <span className="tiny dim">{view.approved ? `Your last ${Math.min(6, view.approved)} approved video${view.approved === 1 ? "" : "s"}` : "Approve a video first; until then this shot stays on you."}</span>}
            </span>
            <select className="input small" aria-label={`On screen at ${mmss(m.t)}`} value={c.type} disabled={m.locked} title={m.locked ? "The opening line stays on you" : undefined}
              onChange={(e) => { const type = e.target.value as SceneKind; set(m, { type, sound: c.sound, ...(type === "follow" ? { name: (view as { companyName?: string }).companyName } : {}) }); }}>
              <optgroup label="From your words">{(Object.keys(SHOT_LABEL) as SceneKind[]).filter((k) => !CUSTOM_KINDS.includes(k)).map((k) => <option key={k} value={k}>{SHOT_LABEL[k]}</option>)}</optgroup>
              <optgroup label="Add your own">{CUSTOM_KINDS.map((k) => <option key={k} value={k}>{SHOT_LABEL[k]}</option>)}</optgroup>
            </select>
            <select className="input small" aria-label={`Sound at ${mmss(m.t)}`} value={c.sound ?? "auto"} onChange={(e) => set(m, { ...c, sound: e.target.value as SoundPick })}>
              {(Object.keys(SOUND_LABEL) as SoundPick[]).map((k) => <option key={k} value={k}>{k === "auto" ? (m.autoSound ? `Auto · ${m.autoSound}` : "Auto · none") : SOUND_LABEL[k]}</option>)}
            </select>
          </div>
        );
      })}
    </section>
  );
}

const lookBody = (look: Look) => ({ pace: look.pace, style: look.style, grade: look.grade, capScale: look.capScale, music: look.music, sfx: look.sfx });

/** Screen 3: the storyboard. The plan per shot before anything renders. */
export function StoryboardView({ view, onChange, onBackToScript }: { view: View2; onChange: (v: JobView) => void; onBackToScript: () => void }) {
  const { job, status } = view;
  const [rows, setRows] = useState<Rows>({});
  const [look, setLook] = useState<Look>({});
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const style = STYLES[look.style ?? job.style], grade = look.grade ?? job.grade ?? "natural", cap = look.capScale ?? job.capScale ?? 1;
  const dirty = Object.keys(rows).length > 0 || Object.values(look).some((v) => v !== undefined);
  async function send(action: "plan" | "draft") {
    setBusy(true); setErr("");
    try { onChange(await patch(job.id, { changes: { ...lookBody(look), moments: rows }, action })); setRows({}); setLook({}); }
    catch (e) { setErr((e as Error).message); }
    setBusy(false);
  }
  const music = look.music ?? job.music, sfx = look.sfx ?? job.sfx;
  return (
    <div className="col" style={{ gap: 18 }}>
      <ChangeIt view={view} onChange={onChange} where="storyboard" />
      <div className="row" style={{ justifyContent: "space-between", gap: 10 }}>
        <span className="small dim">{mmss(status.stats?.after ?? 0)} · {view.moments?.length ?? 0} shots · nothing rendered yet</span>
        <LookControls job={job} look={look} setLook={setLook} />
      </div>
      <div className="vidtwo draft">
        <aside className="col" style={{ gap: 10 }} aria-label="Look">
          <div className="vidlook">
            <img src={`/api/video/${job.id}/file?f=thumb`} alt="" style={{ filter: GRADE_CSS[grade] }} />
            <span className="vidlook-tag">Look sample · not a render</span>
            <span className="vidlook-cap" style={{ fontFamily: `"${style?.captions.family ?? "Inter"}", ${/serif/i.test(style?.captions.family ?? "") ? "Georgia, serif" : "system-ui, sans-serif"}`, fontWeight: style?.captions.weight, fontSize: Math.round(22 * cap) }}>
              {(view.moments?.[1] ?? view.moments?.[0])?.text.split(" ").slice(0, 4).join(" ")}
            </span>
          </div>
          <div className="card col" style={{ gap: 8, padding: "12px 14px" }}>
            <label className="row small" style={{ justifyContent: "space-between" }}><span>Music bed</span><input type="checkbox" checked={music.on} onChange={(e) => setLook({ ...look, music: { ...music, on: e.target.checked } })} /></label>
            <label className="row small" style={{ justifyContent: "space-between" }}><span>Sound effects</span><input type="checkbox" checked={sfx} onChange={(e) => setLook({ ...look, sfx: e.target.checked })} /></label>
          </div>
        </aside>
        <ShotRows view={view} rows={rows} setRows={setRows} />
      </div>
      <div className="row" style={{ gap: 10 }}>
        <button className="btn primary" onClick={() => send("draft")} disabled={busy}>{busy ? "Starting…" : "Make the draft"}</button>
        {dirty && <button className="btn" onClick={() => send("plan")} disabled={busy} title="Plan the shots again with these changes, without rendering">Update the storyboard</button>}
        {dirty && <button className="btn ghost" onClick={() => { setRows({}); setLook({}); }}>Undo changes</button>}
        <button className="btn ghost" onClick={onBackToScript}>Back to the script</button>
        <span className="small dim">{err ? <span style={{ color: "var(--er)" }}>{err}</span> : "About 3 minutes."}</span>
      </div>
    </div>
  );
}

// ── Screen 4: the draft ─────────────────────────────────────────────────────────────────────────────────────────────
export function DraftView({ view, onChange, onBackToScript }: { view: View2; onChange: (v: JobView) => void; onBackToScript: () => void }) {
  const { job, status } = view;
  const [rows, setRows] = useState<Rows>({});
  const [look, setLook] = useState<Look>({});
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const dirty = Object.keys(rows).length > 0 || Object.values(look).some((v) => v !== undefined);
  const music = look.music ?? job.music, sfx = look.sfx ?? job.sfx;

  async function send(action: "draft" | "approve") {
    setBusy(true); setErr("");
    try { const v = await patch(job.id, { changes: { ...lookBody(look), moments: rows }, action }); setRows({}); setLook({}); onChange(v); }
    catch (e) { setErr((e as Error).message); }
    setBusy(false);
  }

  return (
    <div className="col" style={{ gap: 18 }}>
      <ChangeIt view={view} onChange={onChange} where="draft" />
      <div className="row" style={{ justifyContent: "flex-end" }}><LookControls job={job} look={look} setLook={setLook} /></div>

      {job.look && <MatchedPanel view={view} onStrike={async (ws) => {
        setBusy(true); setErr("");
        try {
          const base = job.struck ?? (view.prep?.words ?? []).filter((w) => w.why).map((w) => w.i);
          onChange(await patch(job.id, { changes: { struck: [...new Set([...base, ...ws])] }, action: "draft" }));
        } catch (e) { setErr((e as Error).message); }
        setBusy(false);
      }} />}
      <div className="vidtwo draft">
        <section className="col" style={{ gap: 10 }} aria-label="Preview">
          <video key={status.draftN} className="vidplayer" src={`/api/video/${job.id}/file?f=draft&n=${status.draftN ?? 0}`} poster={`/api/video/${job.id}/file?f=poster&n=${status.draftN ?? 0}`} controls playsInline />
          <div className="card col" style={{ gap: 8, padding: "12px 14px" }}>
            <label className="row small" style={{ justifyContent: "space-between" }}><span>Music bed</span><input type="checkbox" checked={music.on} onChange={(e) => setLook({ ...look, music: { ...music, on: e.target.checked } })} /></label>
            <label className="row small" style={{ gap: 12, flexWrap: "nowrap" }}><span className="sub">Level</span><input type="range" min={0} max={1} step={0.05} value={music.level} disabled={!music.on} style={{ flex: 1, accentColor: "var(--acc)" }} onChange={(e) => setLook({ ...look, music: { ...music, level: Number(e.target.value) } })} /></label>
            <label className="row small" style={{ justifyContent: "space-between" }}><span>Sound effects</span><input type="checkbox" checked={sfx} onChange={(e) => setLook({ ...look, sfx: e.target.checked })} /></label>
          </div>
          <a className="btn" href={`/api/video/${job.id}/file?f=draft&download=1`} download><Icon name="out" size={14} />Download</a>
        </section>
        <ShotRows view={view} rows={rows} setRows={setRows} />
      </div>

      <div className="row" style={{ gap: 10 }}>
        {dirty
          ? <button className="btn primary" onClick={() => send("draft")} disabled={busy}>{busy ? "Starting…" : "Update the draft"}</button>
          : job.approvedAt
            ? <span className="vidstage ok">Approved {ago(job.approvedAt)}</span>
            : <button className="btn primary" onClick={() => send("approve")} disabled={busy}>Approve</button>}
        {dirty && <button className="btn ghost" onClick={() => { setRows({}); setLook({}); }}>Undo changes</button>}
        <button className="btn ghost" onClick={onBackToScript}>Back to the script</button>
        <span className="small dim">{err ? <span style={{ color: "var(--er)" }}>{err}</span> : dirty ? "Changes show in about a minute." : job.approvedAt ? "Download it, or attach it to a LinkedIn post." : ""}</span>
      </div>
    </div>
  );
}
