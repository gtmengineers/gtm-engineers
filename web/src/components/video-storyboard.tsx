"use client";
// Video editor: the storyboard is the control center. Steps: Words (cut lines) → Storyboard (every shot as its real
// rendered frame, graded Keep / Change / Drop, with a panel for every decision about a shot) → Watch (the live preview;
// pin a note to a moment) → Export. The Look sets fonts, colors and captions; Your rules are the notes every next video follows.
import { type V2View, type PlayerEl, post, niceName, Stepper, clock, Player, isFace } from "./video-storyboard/shared";
import type { Board, Shot } from "@/video/v2/kit";
import { useMemo, useState, useEffect, useRef, useCallback } from "react";
import { useGtm } from "@/lib/gtm";
import { EFFECTS, libraryEffects } from "@/components/video-effects";
import { HookPicker, ScriptPanel, Lightbox, ReadyToPost } from "./video-storyboard/panels";
import { SidePanel } from "./video-storyboard/look";
import { MomentPanel } from "./video-storyboard/moment";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

export { Stepper, niceName } from "./video-storyboard/shared";
export type { V2View } from "./video-storyboard/shared";
export { EditorWait } from "./video-storyboard/wait";

export function StoryboardView({ view, onChange }: { view: V2View; onChange: (v: V2View) => void }) {
  const { job, status } = view;
  const board = view.board as Board | undefined;
  const shots = useMemo(() => board?.shots ?? [], [board]);
  const lines = view.lines;
  const D = view.duration || lines[lines.length - 1]?.e || 1;
  const st = status as { version?: number; exportedVersion?: number; error?: string; step?: string };
  const version = st.version ?? view.versions[view.versions.length - 1]?.n ?? 1;
  const stage = status.stage as string;
  const working = ["planning", "building", "briefing", "rendering"].includes(stage);
  const rendering = stage === "rendering";
  const finished = stage === "draft" || (st.exportedVersion != null && !rendering && view.versions.length > 0);
  const outOfDate = finished && st.exportedVersion != null && version > st.exportedVersion;
  const [cur, setCur] = useState(0);
  const [panel, setPanel] = useState<"moment" | "all" | "text" | "brand">("moment");
  const [busy, setBusy] = useState("");
  const [err, setErr] = useState("");
  const [toast, setToast] = useState("");
  const [queue, setQueue] = useState<{ body: Record<string, unknown>; done: string }[]>([]);
  const [updating, setUpdating] = useState<Record<number, string>>({});
  const [shown, setShown] = useState(version);
  const [playT, setPlayT] = useState<number | null>(null);
  const [qr, setQr] = useState(false);
  // Step 3 (the storyboard, full screen) comes first until the customer says it looks right; then the editor.
  const checked = !!(status as { storyboardOk?: boolean }).storyboardOk;
  const [screen, setScreen] = useState<"board" | "edit">(checked ? "edit" : "board");
  const [light, setLight] = useState<number | null>(null);
  // The sound effects placed in the page (library sounds), to list on each moment.
  const [sounds, setSounds] = useState<{ at: number; name: string; src: string }[]>([]);
  useEffect(() => { fetch(`/api/video/${job.id}/preview/sounds.json?v=${shown}`).then((r) => (r.ok ? r.json() : [])).then(setSounds).catch(() => setSounds([])); }, [job.id, shown]);
  const [qrSrc, setQrSrc] = useState("");
  const [posting, setPosting] = useState(false);
  const [scriptOpen, setScriptOpen] = useState(false);
  useEffect(() => { if (!qr || qrSrc) return; import("qrcode").then((Q) => Q.toDataURL(`${location.origin}/creatives/video/${job.id}`, { margin: 1, width: 240 })).then(setQrSrc).catch(() => {}); }, [qr, qrSrc, job.id]);
  const brand = useGtm().creatives.brand ?? undefined;
  const all = useMemo(() => [...EFFECTS, ...libraryEffects(view.library ?? [])], [view.library]);
  useEffect(() => { if (!working) setShown(version); }, [working, version]);
  useEffect(() => { if (!toast) return; const t = setTimeout(() => setToast(""), 3200); return () => clearTimeout(t); }, [toast]);
  useEffect(() => { if (!working && !busy && !queue.length) setUpdating({}); }, [working, busy, queue.length, version]);

  const player = useRef<PlayerEl | null>(null);
  const api = useCallback((el: PlayerEl | null) => { player.current = el; }, []);
  const noop = useCallback(() => {}, []);
  const onTime = useCallback((t: number) => setPlayT(t), []);
  const playing = playT != null ? Math.max(0, lines.findIndex((l, i) => playT >= l.s - 0.05 && (i === lines.length - 1 || playT < lines[i + 1].s - 0.05))) : -1;

  async function act(body: Record<string, unknown>, done?: string) {
    setBusy(String(body.action)); setErr("");
    try { onChange(await post(job.id, body)); if (done) setToast(done); } catch (e) { setErr((e as Error).message); }
    setBusy("");
  }
  // One change at a time: while one runs, the next waits and goes out by itself. Nothing locks.
  const send = (body: Record<string, unknown>, done: string, shot?: number, what?: string) => {
    if (shot != null) setUpdating((u) => ({ ...u, [shot]: what ?? "Updating" }));
    if (working || busy || queue.length) { setQueue((q) => [...q, { body, done }]); setToast("Saved · it runs when the current change finishes"); return; }
    void act(body, done);
  };
  useEffect(() => {
    if (working || busy || !queue.length) return;
    const [next, ...rest] = queue; setQueue(rest); void act(next.body, next.done);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [working, busy, queue]);

  const frame = (k: number) => `/api/video/${job.id}/preview/shots/shot-${k}.jpg?v=${shown}`;
  // The player fades in over the moment's picture once it has had time to draw (no black box while it loads).
  const [ready, setReady] = useState<unknown>(null);
  useEffect(() => { const t = setTimeout(() => setReady(shown), 1800); return () => clearTimeout(t); }, [shown]);
  const name = niceName(job.name || "Video");
  // Show the moment with its graphic in place: seek to just after it lands (or a third of the way in).
  const momentTime = (k: number) => { const l = lines[k]; if (!l) return 0; const p = shots[k]?.pieces.find((x) => "at" in x && x.kind !== "grade") as { at: number } | undefined;
    const land = p ? view.words?.[p.at]?.s : undefined; return Math.min(l.e - 0.1, land != null ? land + 0.9 : l.s + (l.e - l.s) / 3); };
  const select = (k: number) => { if (k < 0 || k >= shots.length) return; setCur(k); setPanel("moment"); player.current?.pause?.(); player.current?.seek?.(Math.max(0, momentTime(k))); };
  const edit = (k: number, next: Shot, what: string) => send({ action: "edit", beat: k, shot: next, why: `Moment ${k + 1}: ${what}` }, `Moment ${k + 1}: ${what}`, k, "Updating");
  const toClaude = (k: number | null, text: string, remember: boolean, what: string) => send({ action: "comment", text, beat: k, rememberAsRule: remember }, k == null ? "Sent to Claude" : `Claude is changing moment ${k + 1} · about a minute`, k ?? undefined, what);
  const last = view.versions[view.versions.length - 1];
  const canUndo = version > 1 && !working && !busy && !/^Cut /.test(last?.why ?? "");
  const sh = shots[cur];
  const tag = rendering ? "Making your video" : working || busy ? "Updating" : outOfDate ? "Changed since your video" : finished ? "Finished" : "Draft";
  const sections = [...new Set(shots.map((s) => s.section ?? ""))];

  if (!board) return null;
  const steps = <Stepper at={screen === "board" ? 3 : 4} onGo={(n) => { if (n === 3) setScreen("board"); if (n === 4) { if (!checked) void act({ action: "checked" }); setScreen("edit"); } }} />;
  if (screen === "board") return (
    <div className="vx ve sb">
      <header className="vx-top">
        <div className="vx-name"><a className="vx-back" href="/creatives/video" aria-label="My videos">←</a><div><b>{name}</b><span>{shots.length} moments · {clock(D)}</span></div>{(working || busy) && <span className="dr-tag on"><i />Updating</span>}</div>
        {steps}
        <div className="vx-topr">
          <button className="ve-icon" onClick={() => setScriptOpen(true)} title="The whole recording as text: bring back cut words, pauses and breaths">Script</button>
          <button className="ve-icon" disabled={!canUndo} title={canUndo ? `Undo: ${last?.why}` : "Nothing to undo"} onClick={() => act({ action: "restore", version: version - 1 }, `Undone: ${last?.why}`)}>↶ Undo</button>
          <button className="vx-export" onClick={() => { if (!checked) void act({ action: "checked" }); setScreen("edit"); }}>Looks right · next</button>
        </div>
      </header>
      {(err || stage === "failed") && <div className="dr-err"><span>{err || st.error || "Something went wrong."}</span><button className="vx-ghost" onClick={() => setErr("")}>Dismiss</button></div>}
      <div className="sb-body">
        <div className="sb-intro"><h1>Your storyboard</h1><p>Every moment, as it will look. Click one to change it.</p></div>
        {board.direction && <div className="sb-plan"><span className="dr-lab">Claude&rsquo;s plan</span><p>{board.direction}</p></div>}
        <HookPicker view={view} board={board} frame={frame} updating={updating[0]} onUse={(h) => send({ action: "alt", beat: 0, alt: h.id }, `Hook: ${h.title}`, 0, "Updating")}
          onAct={(body, done) => send(body, done)} onSave={async (body) => { onChange(await post(job.id, body)); setToast("Hook words saved"); }} />
        <div className="sb-grid">{shots.map((s, k) => {
          const sec = s.section && (k === 0 || shots[k - 1].section !== s.section) ? s.section : "";
          return (
            <button key={k} className="sb-card" onClick={() => setLight(k)} aria-label={`Moment ${k + 1}: ${lines[k]?.text ?? ""}`}>
              <span className={`sb-sectag ${sec ? "" : "none"}`}>{sec || "·"}</span>
              <span className="sb-pic"><img src={frame(k)} alt="" loading="lazy" /><span className="n">{k + 1}</span>{updating[k] && <span className="dr-spin"><i /></span>}</span>
              <span className="sb-line">{lines[k]?.text}</span>
            </button>);
        })}</div>
      </div>
      {scriptOpen && <ScriptPanel view={view} onClose={() => setScriptOpen(false)} onApply={(body) => act(body, "Cutting your video again · about a minute")} />}
      {light != null && shots[light] && <Lightbox view={view} board={board} k={light} all={all} frame={frame} updating={updating[light]}
        onClose={() => setLight(null)} onGo={(d) => setLight((x) => (x == null ? x : Math.max(0, Math.min(shots.length - 1, x + d))))}
        onStyle={(id, nm) => send({ action: "style", beat: light, style: id, name: nm }, `Moment ${light + 1}: ${nm}`, light, "Updating")}
        onAlt={(aid, title) => send({ action: "alt", beat: light, alt: aid }, `Moment ${light + 1}: ${title}`, light, "Updating")}
        version={version}
        onBack={(v) => { if (v < version) void act({ action: "restore", version: v }, `Moment ${light + 1}: back to how it was`); }}
        onEdit={(n, w) => edit(light, n, w)}
        onClaude={(t) => toClaude(light, t, false, "your change")} />}
      <LiveStatus className="sb2-toast">{toast}</LiveStatus>
    </div>
  );
  return (
    <div className="vx ve dr">
      <header className="vx-top">
        <div className="vx-name"><a className="vx-back" href="/creatives/video" aria-label="My videos">←</a><div><b>{name}</b><span>{shots.length} moments · {clock(D)}</span></div><span className={`dr-tag ${tag === "Draft" ? "" : tag === "Finished" ? "ok" : tag === "Changed since your video" ? "warn" : "on"}`}>{(working || busy) && <i />}{tag}</span></div>
        {steps}
        <div className="vx-topr">
          <button className="ve-icon" onClick={() => setScriptOpen(true)} title="The whole recording as text: bring back cut words, pauses and breaths">Script</button>
          <button className="ve-icon" disabled={!canUndo} title={canUndo ? `Undo: ${last?.why}` : "Nothing to undo"} onClick={() => act({ action: "restore", version: version - 1 }, `Undone: ${last?.why}`)}>↶ Undo</button>
          {finished && !outOfDate && !rendering && <button className="ve-icon" onClick={() => setQr(!qr)} aria-expanded={qr}>Send to my phone</button>}
          {finished && !outOfDate && !rendering
            ? <button className="vx-export" onClick={() => setPosting(true)}>Download &amp; post</button>
            : <button className="vx-export" disabled={working || !!busy || queue.length > 0} title={working ? "Wait for the current change to finish" : undefined} onClick={() => act({ action: "approve" }, "Making your video · a few minutes. You can leave this page.")}>{rendering ? "Creating your video…" : outOfDate ? "Update my video" : "Make and download video"}</button>}
          {/* One button; the download starts from the finished video. */}
        </div>
      </header>
      {scriptOpen && <ScriptPanel view={view} onClose={() => setScriptOpen(false)} onApply={(body) => act(body, "Cutting your video again · about a minute")} />}
      {posting && <ReadyToPost view={view} board={board} frame={frame} onClose={() => setPosting(false)} onAct={(body, done) => act(body, done)} />}
      {qr && <div className="dr-qr" role="dialog" aria-label="Send to my phone">
        {qrSrc ? <img src={qrSrc} alt="QR code that opens this video" /> : <span className="dr-qrph" />}
        <div><b>Scan with your phone's camera</b><span>It opens this video. Sign in, then tap Download video. It saves to your phone, ready for Instagram or TikTok.</span>
          <button className="vx-ghost" onClick={() => { void navigator.clipboard?.writeText(`${location.origin}/creatives/video/${job.id}`).then(() => setToast("Link copied")).catch(() => {}); }}>Copy the link instead</button></div>
        <button className="vx-x" onClick={() => setQr(false)} aria-label="Close">×</button></div>}
      {(err || stage === "failed") && <div className="dr-err"><span>{err || st.error || "Something went wrong."}</span><button className="vx-ghost" onClick={() => { setErr(""); onChange({ ...view }); }}>Dismiss</button></div>}

      <div className="dr-main">
        <section className="dr-left" aria-label="All moments">
          <div><h1>Your draft</h1><p>{shots.length} moments, one for each thing you say. Click one to change it.</p></div>
          {sections.map((secName) => (
            <div key={secName} className="dr-sec">
              {secName && <span className="dr-sech">{secName}</span>}
              <div className="dr-grid">{shots.map((s, k) => (s.section ?? "") === secName ? (
                <button key={k} className={`dr-m ${k === cur ? "on" : ""} ${k === playing && playing !== cur ? "play" : ""}`} onClick={() => select(k)} aria-label={`Moment ${k + 1}: ${lines[k]?.text ?? ""}`} title={lines[k]?.text}>
                  <img src={frame(k)} alt="" loading="lazy" /><span className="n">{k + 1}</span>
                  {updating[k] && <span className="dr-spin"><i /></span>}
                </button>) : null)}</div>
            </div>))}
          <div className="dr-whole">
            <span className="dr-lab">Whole video</span>
            <button className={panel === "text" ? "on" : ""} onClick={() => setPanel(panel === "text" ? "moment" : "text")}><span>Captions</span><em>Adjust</em></button>
            <button className={panel === "brand" ? "on" : ""} onClick={() => setPanel(panel === "brand" ? "moment" : "brand")}><span>Brand</span><em>{brand ? brand.logoText : "Adjust"}</em></button>
            <div className="dr-snd"><span>Sound effects</span><div className="sb2-seg" role="group" aria-label="Sound effects">{(["on", "softer", "off"] as const).map((v) => (
              <button key={v} className={(board.look?.sounds ?? "on") === v ? "on" : ""} onClick={() => (board.look?.sounds ?? "on") !== v && send({ action: "look", look: { ...(board.look ?? {}), sounds: v } }, v === "off" ? "Sound effects off" : v === "softer" ? "Sound effects softer" : "Sound effects on")}>{v === "on" ? "On" : v === "softer" ? "Softer" : "Off"}</button>))}</div></div>
          </div>
        </section>

        <section className="dr-center" aria-label="Your video">
          <div className="dr-stage">
            <button className="dr-nav" aria-label="Previous moment" disabled={cur <= 0} onClick={() => select(cur - 1)}>‹</button>
            <div className={`dr-pbox ${ready === shown ? "ready" : ""}`}><img className="dr-poster" src={frame(cur)} alt="" /><Player src={`/api/video/${job.id}/preview/index.html?v=${shown}`} onTime={onTime} onEnded={noop} api={api} />
              {updating[cur] && <span className="dr-pbusy"><i />{updating[cur] === "Updating" ? "Redrawing this moment" : `Claude: ${updating[cur]}`}</span>}</div>
            <button className="dr-nav" aria-label="Next moment" disabled={cur >= shots.length - 1} onClick={() => select(cur + 1)}>›</button>
          </div>
          <div className="dr-under">
            <button className="dr-play" onClick={() => { player.current?.seek?.(0); player.current?.play?.(); }}>▶ Play from the start</button>
            <span>Moment {cur + 1} of {shots.length} · {clock(D)} in all</span>
          </div>
        </section>

        <section className="dr-right" aria-label={panel === "moment" ? "This moment" : "Settings"}>
          {panel === "text" || panel === "brand"
            ? <SidePanel kind={panel} view={view} board={board} brand={brand} frame={`/api/video/${job.id}/preview/beats/beat-${Math.max(0, shots.findIndex((x) => isFace(x) && x.stage === "full"))}.jpg?v=${shown}`} onBack={() => setPanel("moment")}
                onApply={(look, cap, what) => { setPanel("moment"); send({ action: "look", look, ...(cap != null ? { captionStyle: cap } : {}) }, `${what} · every moment is redrawing`); }} onUnrule={(id) => act({ action: "unrule", rule: id })} />
            : sh ? <MomentPanel key={`${cur}-${version}`} view={view} board={board} k={cur} all={all} frame={frame} showAll={panel === "all"} onShowAll={(v) => setPanel(v ? "all" : "moment")}
                updating={updating[cur]} onEdit={(n, w) => edit(cur, n, w)} onClaude={(t, rem, w) => toClaude(cur, t, rem, w)}
                onCut={(r, n) => send({ action: "cut", ranges: r }, `Removed ${n} word${n > 1 ? "s" : ""} · the video is re-timing (about a minute)`, cur, "Removing")}
                onFix={(i, w) => send({ action: "word", i, w }, `Fixed to “${w}”`, cur, "Updating")}
                sounds={sounds.filter((x) => x.at >= (lines[cur]?.s ?? 0) - 0.25 && x.at < (lines[cur + 1]?.s ?? D) - 0.25)}
                onStyle={(id, nm) => send({ action: "style", beat: cur, style: id, name: nm }, `Moment ${cur + 1}: ${nm}`, cur, "Updating")}
                onAlt={(aid, title) => send({ action: "alt", beat: cur, alt: aid }, `Moment ${cur + 1}: ${title}`, cur, "Updating")}
                onAnimate={() => send({ action: "animate", beat: cur }, `Claude is making a full-screen animation for moment ${cur + 1} · about 2–4 minutes`, cur, "a full-screen animation")} /> : null}
        </section>
      </div>
      <LiveStatus className="sb2-toast">{toast}</LiveStatus>
    </div>
  );
}
