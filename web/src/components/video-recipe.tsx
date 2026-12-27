"use client";
import { everyVisible } from "@/lib/poll";
// "Make it like this": a reference (link or file) → its recipe, each line with what we saw and a menu to change it →
// applied to the customer's own clip. On the draft: "How close it is". Talking-head only: no AI footage.
import { useEffect, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { FxCredit } from "@/components/video-fx-credit";
import { PACES, type Pace } from "@/video/lib/pace";
import { STYLES } from "@/video/styles";
import type { Graphics, Zooms } from "@/video/lib/recipe";
import type { JobView } from "@/pipeline/video/jobs";

export type RecipeChoice = { refId: string; pace: Pace; style: string; zooms: Zooms; graphics: Graphics; target?: number; music: boolean; sfx: boolean; off?: string[] };

const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.round(t % 60)).padStart(2, "0")}`;

/** Send a file in pieces to a job (clip or reference). */
export async function sendPieces(id: string, file: File, partBytes: number, onPct: (n: number) => void) {
  const n = Math.ceil(file.size / partBytes);
  for (let part = 0; part < n; part++) {
    const body = file.slice(part * partBytes, Math.min(file.size, (part + 1) * partBytes));
    let ok = false;
    for (let attempt = 0; attempt < 3 && !ok; attempt++) {
      const u = await fetch(`/api/video/${id}/upload?part=${part}`, { method: "PUT", body }).catch(() => null);
      ok = !!u?.ok;
      if (u && !u.ok && u.status !== 502 && u.status !== 503) throw new Error((await u.json().catch(() => ({}))).error ?? "Upload failed");
    }
    if (!ok) throw new Error("The upload dropped. Check your connection and try again.");
    onPct(Math.round(((part + 1) / n) * 100));
  }
  const f = await fetch(`/api/video/${id}/upload`, { method: "POST" });
  if (!f.ok) throw new Error((await f.json().catch(() => ({}))).error ?? "Upload failed");
}

const ZOOM_LABEL: Record<Zooms, string> = { none: "None", rare: "Rarely", gentle: "Gentle, regular", strong: "Strong, frequent" };
const GRAPHICS_LABEL: Record<Graphics, string> = { none: "None", few: "A few", plenty: "Plenty" };

export function RecipeMaker({ initialUrl, startRef, inline, onChange }: { initialUrl?: string; startRef?: JobView; inline?: boolean; onChange: (c: RecipeChoice | null) => void }) {
  const [url, setUrl] = useState(initialUrl ?? "");
  const [refId, setRefId] = useState<string | null>(null);
  const [view, setView] = useState<JobView | null>(null);
  const [recent, setRecent] = useState<JobView[]>([]);
  const [sending, setSending] = useState<number | null>(null);
  const [err, setErr] = useState("");
  const [c, setC] = useState<RecipeChoice | null>(null);
  const [keepLength, setKeepLength] = useState(false);
  // Inline (the start page): the moment switches show; the rest is one line until "Adjust".
  const [more, setMore] = useState(!inline);
  const filePick = useRef<HTMLInputElement>(null);
  const started = useRef(false);

  // A saved template opens straight on its recipe.
  useEffect(() => { if (startRef?.recipe) { setRefId(startRef.job.id); setView(startRef); } }, [startRef]);
  useEffect(() => { fetch("/api/video?kind=ref").then((r) => r.json()).then((d) => setRecent((d.videos ?? []).filter((v: JobView) => v.recipe).slice(0, 6))).catch(() => {}); }, []);

  async function read(body: Record<string, unknown>, file?: File) {
    setErr(""); setView(null); setC(null); onChange(null);
    try {
      const r = await fetch("/api/video", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ kind: "ref", ...body }) });
      const d = await r.json(); if (!r.ok) throw new Error(d.error ?? "Couldn't read it");
      if (file) { setSending(0); await sendPieces(d.id, file, d.partBytes, setSending); setSending(null); }
      setRefId(d.id);
    } catch (e) { setErr((e as Error).message); setSending(null); }
  }
  // A link handed over from Swipe files starts reading straight away.
  useEffect(() => { if (initialUrl && !started.current) { started.current = true; void read({ url: initialUrl }); } }, [initialUrl]); // eslint-disable-line react-hooks/exhaustive-deps

  // Poll the reference until its recipe is ready.
  useEffect(() => {
    if (!refId) return;
    let stop = false;
    const tick = async () => {
      const r = await fetch(`/api/video/${refId}`).catch(() => null);
      if (stop || !r?.ok) return;
      const v = (await r.json()) as JobView;
      setView(v);
      if (v.status.stage === "recipe" || v.status.stage === "failed") stopPoll();
    };
    const stopPoll = everyVisible(tick, 1500); void tick();
    return () => { stop = true; stopPoll(); };
  }, [refId]);

  // First choices = what we saw.
  const recipe = view?.recipe;
  useEffect(() => {
    if (!recipe || !refId) return;
    const next: RecipeChoice = { refId, pace: recipe.pace.id, style: recipe.captions.style, zooms: recipe.zooms.level, graphics: recipe.graphics.level, target: recipe.duration, music: false, sfx: true, off: [] };
    setC(next); onChange(next);
  }, [recipe, refId]); // eslint-disable-line react-hooks/exhaustive-deps
  const set = (p: Partial<RecipeChoice>) => { if (!c) return; const next = { ...c, ...p }; setC(next); onChange(next); };
  const pickRecent = (v: JobView) => { setRefId(v.job.id); setView(v); };

  const reading = !!refId && (!view || view.status.stage === "reading" || view.status.stage === "uploading");
  const failed = view?.status.stage === "failed";

  return (
    <div className="col" style={{ gap: 18 }}>
      {!startRef && inline && refId && recipe && <div className="vref-sel">
        <img src={`/api/video/${refId}/file?f=thumb`} alt="" onError={(e) => { (e.currentTarget as HTMLImageElement).style.visibility = "hidden"; }} />
        <span title="We copy how it's edited only. Never their footage, words, music or brand."><b>{view?.job.name}</b><small className="vn-ok">✓ Reel ready</small></span>
        <button className="btn" onClick={() => { setRefId(null); setView(null); setC(null); onChange(null); }}>Change reel</button>
      </div>}
      {!startRef && inline && !(refId && recipe) && <div className="vref-in">
        <div className="vref-row">
          <input id="vref" className="input" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="Paste an Instagram or TikTok link" aria-label="Reel link"
            onKeyDown={(e) => { if (e.key === "Enter" && url.trim()) void read({ url: url.trim() }); }} />
          <button className="btn primary" disabled={!url.trim() || reading} onClick={() => read({ url: url.trim() })}>Use this reel</button>
          <input ref={filePick} type="file" accept="video/*" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) void read({ name: f.name, size: f.size }, f); }} />
          <button className="btn" disabled={reading} onClick={() => filePick.current?.click()} title="Upload the reel's video file instead">Upload</button>
        </div>
        {recent.length > 0 && <div className="vref-used"><span>Or one you&rsquo;ve used</span>{recent.map((v) => (
          <button key={v.job.id} className={`vref-chip ${refId === v.job.id ? "on" : ""}`} onClick={() => pickRecent(v)} title={v.job.name}>
            <img src={`/api/video/${v.job.id}/file?f=thumb`} alt="" onError={(e) => { (e.currentTarget as HTMLImageElement).style.visibility = "hidden"; }} />{v.job.name.replace(/^(TikTok|Instagram) · /, "")}</button>))}</div>}
        {sending !== null && <span className="small dim">Uploading {sending}%</span>}
        {reading && sending === null && view && <span className="small dim">{view.status.step ?? "Reading it"}… about 30 seconds</span>}
        {(err || failed) && <span className="small" style={{ color: "var(--er)" }}>{err || view?.status.error}</span>}
      </div>}
      {!startRef && !inline && <section className="card vidref" aria-label="Reference">
        {view && (view.status.stage === "recipe" || reading) && refId
          ? <img src={`/api/video/${refId}/file?f=thumb`} alt="The reference" className="vidrefthumb" onError={(e) => { (e.currentTarget as HTMLImageElement).style.visibility = "hidden"; }} />
          : <span className="vidrefthumb ph"><Icon name="video" size={18} /></span>}
        <div className="col grow" style={{ gap: 8, minWidth: 0 }}>
          <label className="small" htmlFor="vref"><b>Like this</b> <span className="dim">A video ad or post you like: paste its link, or upload it</span></label>
          <div className="row" style={{ gap: 8, flexWrap: "nowrap" }}>
            <input id="vref" className="input" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="Instagram or TikTok link (or LinkedIn, Meta Ad Library, YouTube)"
              onKeyDown={(e) => { if (e.key === "Enter" && url.trim()) void read({ url: url.trim() }); }} />
            <button className="btn primary" disabled={!url.trim() || reading} onClick={() => read({ url: url.trim() })}>Read it</button>
            <input ref={filePick} type="file" accept="video/*" hidden onChange={(e) => { const f = e.target.files?.[0]; if (f) void read({ name: f.name, size: f.size }, f); }} />
            <button className="btn" disabled={reading} onClick={() => filePick.current?.click()}>Upload</button>
          </div>
          {recent.length > 0 && !refId && (
            <div className="row" style={{ gap: 6 }}><span className="tiny dim">Used before:</span>{recent.map((v) => <button key={v.job.id} className="chip" onClick={() => pickRecent(v)}>{v.job.name.slice(0, 32)}</button>)}</div>
          )}
          {sending !== null && <span className="small dim">Uploading {sending}%</span>}
          {reading && sending === null && view && <span className="small dim">{view.status.step ?? "Reading it"}… about 30 seconds. We keep only the recipe, never the video.</span>}
          {(err || failed) && <span className="small" style={{ color: "var(--er)" }}>{err || view?.status.error}</span>}
        </div>
      </section>}

      {recipe && c && (
        <section className={inline ? "vidrecipe inl" : "card vidrecipe"} aria-labelledby="recipe-h">
          {!inline && <div className="row" style={{ justifyContent: "space-between", padding: "14px 18px", boxShadow: "0 1px 0 var(--line)" }}>
            <div><h2 id="recipe-h" style={{ margin: 0 }}>What Claude picked up</h2><span className="small dim" title="Your video gets the same edit, in your brand. We keep how it's edited, never their video.">Switch off anything you don&rsquo;t want</span></div>
          </div>}
          {(recipe.moments ?? []).length > 0 && <div className="vidmoments">
            <b>Include these kinds of moments</b>
            <div className="vidmgrid">{recipe.moments!.map((m) => { const on = !(c.off ?? []).includes(m.id); return (
              <button key={m.id} className={`vidmk ${on ? "on" : ""}`} aria-pressed={on} title={on ? "Switch off" : "Switch on"} onClick={() => set({ off: on ? [...(c.off ?? []), m.id] : (c.off ?? []).filter((x) => x !== m.id) })}>
                {inline ? null : m.id !== "you" && m.id !== "colour" ? <img src={`/video/fx/${m.id}.jpg`} alt="" onError={(e) => { (e.currentTarget as HTMLImageElement).style.visibility = "hidden"; }} /> : <span className="ph"><Icon name="video" size={14} /></span>}
                <span className={`vidmbox ${on ? "on" : ""}`} aria-hidden="true">{on ? "✓" : ""}</span>
                <span><b>{m.id === "you" ? "You talking to camera" : m.label}</b><small>{Math.round(m.share * 100)}% of the reel</small></span>
              </button>); })}</div>
            {!inline && <FxCredit />}
          </div>}
          {!more && <div className="vidrsum"><span>{[PACES[c.pace].label + " pace", (STYLES[c.style]?.name ?? c.style) + " captions", ZOOM_LABEL[c.zooms].split(",")[0].toLowerCase() + " zooms", `about ${mmss(c.target ?? recipe.duration)}`, c.sfx ? "sound effects on" : "no sound effects"].join(" · ")}</span>
            <button className="btn small" onClick={() => setMore(true)}>Adjust</button></div>}
          {more && <>
          <div className="vidrline"><b>Pace</b><span className="small sub">{recipe.pace.why}</span>
            <select className="input small" aria-label="Pace" value={c.pace} onChange={(e) => set({ pace: e.target.value as Pace })}>{(["fast", "medium", "relaxed"] as Pace[]).map((p) => <option key={p} value={p}>{PACES[p].label}</option>)}</select></div>
          <div className="vidrline"><b>Captions</b><span className="small sub">{recipe.captions.why}</span>
            <select className="input small" aria-label="Captions" value={c.style} onChange={(e) => set({ style: e.target.value })}>{Object.values(STYLES).map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}</select></div>
          <div className="vidrline"><b>Zooms</b><span className="small sub">{recipe.zooms.why}</span>
            <select className="input small" aria-label="Zooms" value={c.zooms} onChange={(e) => set({ zooms: e.target.value as Zooms })}>{(Object.keys(ZOOM_LABEL) as Zooms[]).map((z) => <option key={z} value={z}>{ZOOM_LABEL[z]}</option>)}</select></div>
          <div className="vidrline"><b>Graphics</b><span className="small sub">{recipe.graphics.why} Ours are built from your own words, never AI footage.</span>
            <select className="input small" aria-label="Graphics" value={c.graphics} onChange={(e) => set({ graphics: e.target.value as Graphics })}>{(Object.keys(GRAPHICS_LABEL) as Graphics[]).map((x) => <option key={x} value={x}>{GRAPHICS_LABEL[x]}</option>)}</select></div>
          <div className="vidrline"><b>Length</b><span className="small sub">{mmss(recipe.duration)}. If yours runs long, we&rsquo;ll suggest lines to strike.</span>
            <select className="input small" aria-label="Length" value={keepLength ? "keep" : "aim"} onChange={(e) => { const k = e.target.value === "keep"; setKeepLength(k); set({ target: k ? undefined : recipe.duration }); }}>
              <option value="aim">Aim for about {mmss(recipe.duration)}</option><option value="keep">Keep my length</option></select></div>
          <div className="vidrline"><b>Sound effects</b><span className="small sub">Small sounds on graphics. Add music in Instagram or TikTok when you post.</span>
            <select className="input small" aria-label="Sound effects" value={c.sfx ? "fx" : "voice"} onChange={(e) => set({ music: false, sfx: e.target.value === "fx" })}>
              <option value="fx">On</option><option value="voice">Off: just my voice</option></select></div>
          <div className="vidrline last"><b>Hook</b><span className="small sub">{recipe.hook.why}</span><span /></div>
          </>}
          {!inline && <div className="tiny dim" style={{ padding: "10px 18px", background: "var(--n25)", boxShadow: "0 -1px 0 var(--line)" }}>We copy how it&rsquo;s edited only. Never their footage, words, music or brand.</div>}
        </section>
      )}

      {recipe && c && !inline && (
        <section className="vidhint col" style={{ gap: 6 }} aria-labelledby="before-h">
          <h2 id="before-h" style={{ margin: 0 }}>Before you record</h2>
          <ul style={{ margin: 0, paddingLeft: 18 }} className="small sub">
            {recipe.hook.kind !== "other" && <li>Open with {({ question: "a question", number: "a number", claim: "a bold claim", story: "a short story" } as Record<string, string>)[recipe.hook.kind]} in the first 2 seconds, like the reference does.</li>}
            <li>Aim for about {Math.round(recipe.duration)} seconds: one idea, one example, one takeaway.</li>
            {c.style === "serif-behind" && <li>Sit back a little so there&rsquo;s room above your head for the big word behind you.</li>}
          </ul>
        </section>
      )}
    </div>
  );
}

/** "How close it is" on the draft of a video made like a reference. */
export function MatchedPanel({ view, onStrike }: { view: JobView; onStrike: (words: number[]) => void }) {
  const look = view.job.look;
  if (!look) return null;
  const r = look.recipe, st = view.status.stats;
  const after = st?.after ?? 0;
  const rows: { ok: boolean; name: string; text: string; action?: { label: string; words: number[] } }[] = [];
  rows.push({ ok: view.job.pace === r.pace.id, name: "Pace", text: view.job.pace === r.pace.id ? `${PACES[view.job.pace].label}, like theirs.` : `${PACES[view.job.pace].label}; theirs is ${PACES[r.pace.id].label.toLowerCase()} (your choice).` });
  rows.push({ ok: view.job.style === r.captions.style, name: "Captions", text: `${STYLES[view.job.style]?.name ?? view.job.style}${view.job.style === r.captions.style ? ", the closest match to theirs." : " (your choice)."}` });
  if (st?.behindWanted) rows.push({ ok: (st.behindPlaced ?? 0) > 0, name: "Word behind", text: (st.behindPlaced ?? 0) > 0 ? `${st.behindPlaced} big word${st.behindPlaced === 1 ? "" : "s"} behind you.` : "Skipped: you're close to the camera, so your face would hide the word. Next time, sit back a little." });
  rows.push({ ok: look.zooms === r.zooms.level, name: "Zooms", text: look.zooms === r.zooms.level ? r.zooms.why : `${ZOOM_LABEL[look.zooms]} (your choice).` });
  rows.push({ ok: look.graphics === r.graphics.level, name: "Graphics", text: `${GRAPHICS_LABEL[look.graphics]}${look.graphics === r.graphics.level ? ", like theirs." : " (your choice)."}` });
  if (look.target) {
    const over = after - look.target;
    let action: { label: string; words: number[] } | undefined;
    if (over > Math.max(3, look.target * 0.1)) {
      // The one sentence (never the opening line) whose removal lands closest to the target.
      const ms = (view.moments ?? []).slice(1).map((m, k, all) => ({ m, len: (all[k + 1]?.t ?? after) - m.t }));
      const best = ms.filter((x) => x.m.words?.length).sort((a, b) => Math.abs(over - a.len) - Math.abs(over - b.len))[0];
      if (best) action = { label: `Strike "${best.m.text.slice(0, 40)}${best.m.text.length > 40 ? "…" : ""}" (about ${mmss(after - best.len)})`, words: best.m.words! };
    }
    rows.push({ ok: Math.abs(over) <= Math.max(3, look.target * 0.1), name: "Length", text: `${mmss(after)}, theirs ${mmss(look.target)}.`, action });
  }
  rows.push({ ok: view.job.music.on === r.sound.music, name: "Sound", text: view.job.music.on ? "Soft music under your voice." : "Voice only." });

  return (
    <section className="card vidmatched" aria-labelledby="close-h">
      <div className="row" style={{ gap: 10, padding: "12px 16px", boxShadow: "0 1px 0 var(--line)" }}>
        <img src={`/api/video/${look.refId}/file?f=thumb`} alt="" style={{ width: 27, height: 48, objectFit: "cover", borderRadius: 4 }} />
        <div><h2 id="close-h" style={{ margin: 0 }}>How close it is</h2><span className="tiny dim">Matched to {look.refName}</span></div>
      </div>
      {rows.map((x) => (
        <div key={x.name} className={`vidmrow ${x.ok ? "" : "warn"}`}>
          <span className="vidmmark" aria-label={x.ok ? "Matched" : "Different"}>{x.ok ? "✓" : "!"}</span><b>{x.name}</b>
          <span className="small sub col" style={{ gap: 6 }}>{x.text}{x.action && <span><button className="btn small" onClick={() => onStrike(x.action!.words)}>{x.action.label}</button></span>}</span>
        </div>
      ))}
    </section>
  );
}
