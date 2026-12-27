"use client";
import { everyVisible } from "@/lib/poll";
// Recreate a video ad: an ad you like → its storyboard (shots, timing, who
// speaks) with your words, written by your own AI → the shots (AI, your own clip, or a graphic) → put together in the
// reference's rhythm → side by side with the reference → Approved creatives.
// AI shots are paid from the wallet (at real cost, shown before anything runs) or on the customer's
// own fal / Higgsfield account (lib/ad-pay.ts, the Make an ad session's).
import { useEffect, useRef, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import { ErrorLine } from "@/components/ui";
import { refundCharge, useCredits } from "@/components/credits";
import { STYLE_PICKS } from "@/components/video-editor";
import { payFor, PROVIDER_NAME, type Pay } from "@/lib/ad-pay";
import { PayWith, usePay } from "@/components/own-keys";
import { fileSrc, type LibAd } from "@/lib/ad-library";
import { gtm, useGtm } from "@/lib/gtm";
import { act } from "@/lib/store";
import { shotUsd, genSeconds, type AdStatus, type ShotPlan, type ShotState, type ShotHow, type BoardShot } from "@/video/lib/adtypes";
import type { RecreateView } from "@/pipeline/ads/recreate";
import { cents } from "@/lib/money";

const KIND_LABEL: Record<BoardShot["kind"], string> = { presenter: "Presenter to camera", product: "Product in use", broll: "B-roll", text: "Text card", end: "Logo and call to action" };
const VOICE_LABEL: Record<BoardShot["voice"], string> = { camera: "Spoken to camera", over: "Voice-over", none: "No voice" };
const HOW_LABEL: Record<ShotHow, string> = { ai: "AI video", upload: "My clip", graphic: "Graphic" };
const mmss = (t: number) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;
/** The gateway price unit for an ad video ($0.20 of real cost); the cost = units × that action's price. */
const UNIT_USD = 0.2;
const unitsFor = (b: BoardShot, takes: number) => Math.max(1, Math.ceil(shotUsd(b.to - b.from, takes) / UNIT_USD));
const file = (id: string, f: string, n?: number) => `/api/ads/recreate/${id}/file?f=${f}${n != null ? `&n=${n}` : ""}`;

async function patch(id: string, body: unknown): Promise<RecreateView> {
  const r = await fetch(`/api/ads/recreate/${id}`, { method: "PATCH", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const d = await r.json(); if (!r.ok) throw new Error(d.error ?? "Couldn't save");
  return d;
}

// ── Start: on Make an ad, the third choice ──────────────────────────────────────────────────────────────────────
export function RecreateStart({ ad }: { ad?: LibAd }) {
  const g = useGtm(); const router = useRouter();
  const [product, setProduct] = useState(g.creatives.brand?.logoText ?? "");
  const [brief, setBrief] = useState(""); const [cta, setCta] = useState(""); const [url, setUrl] = useState("");
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const [list, setList] = useState<RecreateView[] | null>(null);
  useEffect(() => { void fetch("/api/ads/recreate").then((r) => r.json()).then((j) => setList(j.ads ?? [])).catch(() => setList([])); }, []);
  const video = ad?.format === "Video" && ad.video ? ad : undefined;

  const start = async () => {
    if (!video) { setErr("Pick a video ad from the Ad library"); return; }
    if (!brief.trim()) { setErr("Say what your ad is about"); return; }
    setBusy(true); setErr("");
    const r = await fetch("/api/ads/recreate", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
      refAdId: video.id, refCompany: video.company, refVideo: video.video, product, brief, cta, url, brand: g.creatives.brand?.colors?.[0],
    }) }).then(async (x) => ({ ok: x.ok, j: await x.json().catch(() => ({})) })).catch(() => ({ ok: false, j: {} as Record<string, string> }));
    setBusy(false);
    if (!r.ok) { setErr(r.j.error || "Couldn't start. Try again."); return; }
    router.push(`/creatives/ads/recreate/${r.j.id}`);
  };

  return (
    <div className="mkad">
      <div className="card mkform">
        <div className="mkfield"><span className="tiny dim">The ad to recreate</span>
          {video ? <div className="mkref">
              {video.pic && /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(video.pic)} alt="" />}
              <div className="col grow" style={{ gap: 2, minWidth: 0 }}><span className="row small" style={{ gap: 6 }}><Favicon domain={video.domain} size={14} /><b>{video.company}</b></span>
                <span className="tiny dim mkclamp">{video.headline || video.copy || "Video ad"}</span>
                <span className="tiny dim" title="Its shots, timing and rhythm only: never its words, people, logo or footage">Shots and rhythm only</span></div>
              <button className="btn ghost small" onClick={() => router.replace("/creatives/ads?mode=recreate")} aria-label="Remove the reference"><Icon name="x" size={13} /></button>
            </div>
            : <Link className="btn small" href="/creatives/ad-library" style={{ alignSelf: "flex-start" }}><Icon name="grid" size={13} />Pick a video ad from the Ad library</Link>}
          {ad && !video && <span className="tiny" style={{ color: "var(--wn)" }}>That one is a picture ad. Pick a video ad.</span>}
        </div>
        <label className="mkfield"><span className="tiny dim">Your product</span><input className="input" maxLength={60} value={product} onChange={(e) => setProduct(e.target.value)} /></label>
        <label className="mkfield"><span className="tiny dim" title="Your AI writes each shot's words from this">What your ad is about</span>
          <textarea className="input" rows={4} placeholder="Write what it's about" value={brief} onChange={(e) => { setBrief(e.target.value); setErr(""); }} /></label>
        <label className="mkfield"><span className="tiny dim">Call to action</span><input className="input" maxLength={40} placeholder="Button text" value={cta} onChange={(e) => setCta(e.target.value)} /></label>
        <label className="mkfield"><span className="tiny dim">Website</span><input className="input" maxLength={80} placeholder="yoursite.com" value={url} onChange={(e) => setUrl(e.target.value)} /></label>
        {err && <ErrorLine>{err}</ErrorLine>}
        <button className="btn primary" disabled={busy} onClick={start} style={{ alignSelf: "flex-start" }}><Icon name="wand" size={14} />{busy ? "Starting…" : "Copy this ad's shots"}</button>
        <span className="tiny dim">Free. Nothing is charged until you make the shots.</span>
      </div>
      <div className="mkout">
        <b className="small">Your recreated ads</b>
        {!list ? <span className="tiny dim">Loading…</span> : !list.length ? <span className="small dim">None yet. Pick a video ad you like and we&rsquo;ll lay out its shots for your product.</span>
          : <div className="card" style={{ padding: 0 }}>{list.map((v) => (
            <Link key={v.job.id} className="vidrow" href={`/creatives/ads/recreate/${v.job.id}`}>
              {v.status.stage === "ready" ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={file(v.job.id, "poster", v.status.n)} alt="" /> : <span className="vidrowph"><Icon name="video" size={14} /></span>}
              <span className="col grow" style={{ gap: 2, minWidth: 0 }}><b className="small">{v.job.name}</b><span className="tiny dim">{new Date(v.job.createdAt).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}</span></span>
              <span className={`vidstage ${v.job.approvedAt ? "ok" : v.status.stage === "failed" ? "failed" : ""}`}>{v.job.approvedAt ? "Approved" : stageText(v.status)}</span>
            </Link>))}</div>}
      </div>
    </div>
  );
}

function stageText(s: AdStatus) {
  return ({ reading: "Reading the ad", board: "Storyboard", writing: "Writing", shooting: "Making shots", shots: "Shots ready", assembling: "Putting it together", ready: "Ready to check", failed: "Stopped" } as const)[s.stage];
}

// ── The recreation: storyboard → shots → check ──────────────────────────────────────────────────────────────────
type Screen = "board" | "shots" | "check";
const screenOf = (s: AdStatus): Screen => s.stage === "shooting" || s.stage === "shots" ? "shots" : s.stage === "assembling" || s.stage === "ready" ? "check"
  : s.stage === "failed" ? (s.failedStage === "shooting" ? "shots" : s.failedStage === "assembling" ? "check" : "board") : "board";

export function Recreate({ id }: { id: string }) {
  const [v, setV] = useState<RecreateView | null>(null); const [missing, setMissing] = useState(false);
  const [screen, setScreen] = useState<Screen | null>(null);
  const [plans, setPlans] = useState<ShotPlan[] | null>(null);
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const asked = useRef(false); const writes = useRef<number | undefined>(undefined);
  const stage = v?.status.stage;
  const working = !v || stage === "reading" || stage === "writing" || stage === "shooting" || stage === "assembling";

  useEffect(() => {
    let stop = false;
    const load = async () => {
      const r = await fetch(`/api/ads/recreate/${id}`).catch(() => null);
      if (stop) return;
      if (r?.status === 404) { setMissing(true); return; }
      if (!r?.ok) return;
      const n = (await r.json()) as RecreateView;
      setV(n);
      setScreen((s) => s ?? screenOf(n.status));
      // The words arrive (or are rewritten): take them into the editable storyboard.
      if (n.job.shots && writes.current !== (n.job.writes ?? 0)) { writes.current = n.job.writes ?? 0; setPlans(n.job.shots); }
    };
    void load();
    const stopPoll = everyVisible(load, working ? 2500 : 12000);
    return () => { stop = true; stopPoll(); };
  }, [id, working]); // eslint-disable-line react-hooks/exhaustive-deps

  // The storyboard is read: ask the customer's AI for the words, once.
  useEffect(() => {
    if (v && v.status.stage === "board" && v.board && !v.job.shots && !asked.current) { asked.current = true; void patch(id, { action: "write" }).then(setV).catch((e) => setErr((e as Error).message)); }
  }, [v, id]);

  // Shots that failed are given back to the wallet.
  useEffect(() => {
    if (!v || v.status.stage !== "shots" || !v.job.chargeIds?.length) return;
    const failed = v.job.chargeIds.filter((c) => { const i = Number(c.split(":")[0]); const st = v.shots?.find((x) => x.i === i); return st && st.takes.length > 0 && st.takes.every((t) => t.state === "failed"); });
    if (!failed.length) return;
    void Promise.all(failed.map((c) => refundCharge(c.split(":")[1]))).then(() => patch(id, { changes: { dropCharges: failed } })).then(setV).catch(() => {});
  }, [v, id]);

  if (missing) return <div className="card dim">This ad isn&rsquo;t here. <Link href="/creatives/ads?mode=recreate">Start one</Link></div>;
  if (!v || !screen) return <div className="card dim">Loading…</div>;
  const { job, status, board } = v;
  const save = async (body: Record<string, unknown>) => { setBusy(true); setErr(""); try { const n = await patch(id, body); setV(n); return n; } catch (e) { setErr((e as Error).message); return null; } finally { setBusy(false); } };

  return (
    <div className="col" style={{ gap: 16 }}>
      <ol className="vidsteps">
        {(["board", "shots", "check"] as Screen[]).map((s, k) => (
          <li key={s} className={screen === s ? "on" : ["board", "shots", "check"].indexOf(screen) > k ? "done" : ""}>
            <button className="linkbtn" style={{ color: "inherit" }} disabled={(s === "shots" && !v.shots) || (s === "check" && !["ready", "assembling"].includes(stage!) && !(status.n ?? 0))} onClick={() => setScreen(s)}>{["Storyboard", "Shots", "Check"][k]}</button>
          </li>))}
      </ol>
      {err && <ErrorLine>{err}</ErrorLine>}
      {status.stage === "failed" && (
        <div className="card row" style={{ gap: 12 }}><b className="grow">{status.error ?? "Something went wrong."}</b>
          <button className="btn primary" disabled={busy} onClick={() => save({ action: "retry" })}>Try again</button></div>
      )}
      {screen === "board" && <StoryboardScreen v={v} plans={plans} setPlans={setPlans} busy={busy} save={save} onShots={() => setScreen("shots")} onCheck={() => setScreen("check")} />}
      {screen === "shots" && board && <ShotsScreen v={v} busy={busy} save={save} onBoard={() => setScreen("board")} onCheck={() => setScreen("check")} />}
      {screen === "check" && board && <CheckScreen v={v} busy={busy} save={save} onBoard={() => setScreen("board")} onShots={() => setScreen("shots")} />}
      <span className="tiny dim">Recreating {job.refCompany}&rsquo;s ad: its shots and rhythm only. The words are yours, written by your AI{job.writtenBy === "demo" ? " (stand-in words in this demo)" : ""}.</span>
    </div>
  );
}

type SaveFn = (body: Record<string, unknown>) => Promise<RecreateView | null>;

function Progress({ s, text }: { s: AdStatus; text: string }) {
  return (
    <div className="card col" style={{ gap: 12, maxWidth: 560 }}>
      <b>{s.step ?? stageText(s)}</b>
      <div className="vidbar"><span style={{ width: `${Math.max(3, s.pct ?? 0)}%` }} /></div>
      <span className="small dim">{text} You can leave this page.</span>
    </div>
  );
}

// The storyboard screen.
function StoryboardScreen({ v, plans, setPlans, busy, save, onShots, onCheck }: { v: RecreateView; plans: ShotPlan[] | null; setPlans: (p: ShotPlan[]) => void; busy: boolean; save: SaveFn; onShots: () => void; onCheck: () => void }) {
  const { job, status, board } = v; const id = job.id;
  const me = useCredits(); const each = me?.numbers ? me.prices?.["creatives.ad_video"] : undefined;
  const [presenter, setPresenter] = useState(job.presenter); const [narrator, setNarrator] = useState(job.narrator);
  const [music, setMusic] = useState(job.music); const [captions, setCaptions] = useState(job.captions === "clean-bold" && board ? board.captions.style : job.captions);
  const [takes, setTakes] = useState(job.takes ?? 2);
  const [pay, setPay] = useState<Pay | null>(null);
  const [err, setErr] = useState("");
  const payNow = usePay(pay);

  if (!board || status.stage === "reading") return <Progress s={status} text="Finding its shots, who speaks, the caption look and the music. About a minute." />;
  if (status.stage === "writing" || !plans) return <Progress s={{ ...status, step: status.step ?? "Your AI is writing the words" }} text="Your AI writes each shot's words for your product, in the reference's rhythm." />;

  const set = (i: number, p: Partial<ShotPlan>) => setPlans(plans.map((x) => (x.i === i ? { ...x, ...p } : x)));
  const ai = plans.filter((p) => p.how === "ai");
  const credits = each !== undefined ? ai.reduce((n, p) => n + unitsFor(board.shots[p.i], takes) * each, 0) : undefined;
  const seconds = ai.reduce((n, p) => n + genSeconds(board.shots[p.i].to - board.shots[p.i].from) * takes, 0);
  const changes = { shots: plans, presenter, narrator, music, captions };
  const refStyle = STYLE_PICKS.find((s) => s.id === board.captions.style)?.name ?? "Clean Bold";

  const upload = async (i: number, f: File, kind: "photo" | "clip") => {
    setErr("");
    await save({ changes });
    if (kind === "photo") {
      const r = await fetch(`/api/ads/recreate/${id}/upload?shot=${i}&photo=1`, { method: "PUT", body: f });
      if (!r.ok) { setErr((await r.json().catch(() => ({}))).error ?? "Couldn't add the picture"); return; }
    } else {
      const P = 8 * 1024 * 1024; const n = Math.max(1, Math.ceil(f.size / P));
      for (let k = 0; k < n; k++) {
        const r = await fetch(`/api/ads/recreate/${id}/upload?shot=${i}&part=${k}${k === n - 1 ? "&last=1" : ""}`, { method: "PUT", body: f.slice(k * P, (k + 1) * P) });
        if (!r.ok) { setErr((await r.json().catch(() => ({}))).error ?? "Couldn't add the clip"); return; }
      }
    }
    const n = await save({}); if (n?.job.shots) setPlans(plans.map((p) => ({ ...p, photo: n.job.shots![p.i].photo, upload: n.job.shots![p.i].upload, how: n.job.shots![p.i].how })));
  };

  const make = async () => {
    setErr("");
    if (plans.some((p) => p.how === "upload" && !p.upload)) { setErr("Add your clip, or pick another way for that shot"); return; }
    if (!ai.length) { const n = await save({ changes, action: "assemble" }); if (n) onCheck(); return; }
    const ok = await save({ changes }); if (!ok) return;
    const charged: string[] = [];
    if (payNow === "credits") {
      for (const p of ai) {
        const r = await payFor({ action: "creatives.ad_video", units: unitsFor(board.shots[p.i], takes), pay: "credits", ref: `recreate-${id}` });
        if (!r.ok) { await Promise.all(charged.map((c) => refundCharge(c.split(":")[1]))); setErr(r.message); return; }
        if (r.chargeId) charged.push(`${p.i}:${r.chargeId}`);
      }
    }
    const n = await save({ changes: { chargeIds: charged }, action: "shoot", takes, pay: payNow });
    if (!n) { await Promise.all(charged.map((c) => refundCharge(c.split(":")[1]))); return; }
    onShots();
  };

  return (
    <div className="col" style={{ gap: 14 }}>
      <div className="row" style={{ gap: 12, alignItems: "baseline" }}>
        <b>Storyboard</b><span className="small dim">{board.shots.length} shots · {mmss(board.duration)} · {job.writtenBy === "demo" ? "stand-in words (demo)" : "words written by your AI"}. Edit anything.</span>
      </div>
      <div className="card" style={{ padding: 0 }}>
        <div className="rcrow rchead tiny dim"><span>#</span><span>In the reference</span><span>Your shot</span><span>Made with</span></div>
        {plans.map((p) => {
          const b = board.shots[p.i];
          return (
            <div key={p.i} className="rcrow">
              <span className="rcnum">{p.i + 1}</span>
              <div className="row" style={{ gap: 10, alignItems: "flex-start", minWidth: 0 }}>
                {/* eslint-disable-next-line @next/next/no-img-element */}
                <img className="rcthumb" src={file(id, `board-${p.i}`)} alt="" />
                <div className="col" style={{ gap: 3, minWidth: 0 }}>
                  <b className="small">{KIND_LABEL[b.kind]}</b>
                  <span className="tiny dim">{mmss(b.from)}–{mmss(b.to)} · {Math.round((b.to - b.from) * 10) / 10} s</span>
                  {b.voice !== "none" && <span className="vidtag" style={{ alignSelf: "flex-start" }}>{VOICE_LABEL[b.voice]}</span>}
                  {p.i === 0 && <span className="tiny dim">Opens with {board.hook.why.replace(/^Opens with /, "").replace(/ in the first seconds\.$/, "")}</span>}
                </div>
              </div>
              <div className="col" style={{ gap: 6, minWidth: 0 }}>
                {b.voice !== "none" && <textarea className="input small" rows={2} value={p.line} placeholder="What's said" onChange={(e) => set(p.i, { line: e.target.value })} title={`About ${Math.round((b.to - b.from) * 2.5)} words fit`} />}
                {p.how === "graphic" ? <div className="row" style={{ gap: 6 }}>
                    <input className="input small grow" value={p.big ?? ""} placeholder="Big words" onChange={(e) => set(p.i, { big: e.target.value })} />
                    <input className="input small grow" value={p.small ?? ""} placeholder="Small line" onChange={(e) => set(p.i, { small: e.target.value })} />
                  </div>
                  : p.how === "ai" ? <input className="input small" value={p.scene} placeholder={b.kind === "presenter" ? "Where they are (optional)" : "What it shows"} onChange={(e) => set(p.i, { scene: e.target.value })} />
                  : <label className="btn small" style={{ alignSelf: "flex-start" }}>{p.upload ? "Change my clip" : "Add my clip"}<input type="file" accept="video/*" hidden onChange={(e) => e.target.files?.[0] && void upload(p.i, e.target.files[0], "clip")} /></label>}
                {(p.big ?? "").includes("[YOUR NUMBER]") && <span className="tiny" style={{ color: "var(--wn)" }}>Add your real number. We never make one up.</span>}
                {p.how === "ai" && b.kind !== "presenter" && <span className="tiny dim">{p.photo ? <>From your picture · <label className="linkbtn">Change<input type="file" accept="image/*" hidden onChange={(e) => e.target.files?.[0] && void upload(p.i, e.target.files[0], "photo")} /></label></>
                  : <label className="linkbtn" title="The AI shows exactly your product">Use a picture of your product<input type="file" accept="image/*" hidden onChange={(e) => e.target.files?.[0] && void upload(p.i, e.target.files[0], "photo")} /></label>}</span>}
              </div>
              <div className="col" style={{ gap: 6, alignItems: "flex-start" }}>
                <div className="chips">{(["ai", "upload", "graphic"] as ShotHow[]).map((h) => <button key={h} className={p.how === h ? "on" : ""} onClick={() => set(p.i, { how: h })}>{HOW_LABEL[h]}</button>)}</div>
                <span className="tiny dim">{p.how === "ai" ? (payNow === "credits" ? (each !== undefined ? cents(unitsFor(b, takes) * each) : "") : `On your ${PROVIDER_NAME[payNow]} account`) : "Free"}</span>
              </div>
            </div>
          );
        })}
      </div>

      <div className="card col" style={{ gap: 10 }}>
        <label className="rcset"><span>Presenter</span><input className="input small grow" value={presenter} onChange={(e) => setPresenter(e.target.value)} title="The same person in every presenter shot" /></label>
        <label className="rcset"><span>Voice-over</span><input className="input small grow" value={narrator} onChange={(e) => setNarrator(e.target.value)} /></label>
        <div className="rcset"><span>Music</span><div className="chips">
          {([["like", `Like the reference: ${board.music ? "music" : "none"}`], ["calm", "Calm"], ["none", "None"]] as const).map(([k, l]) => <button key={k} className={music === k ? "on" : ""} onClick={() => setMusic(k)}>{l}</button>)}</div></div>
        <label className="rcset"><span>Captions</span><select className="input small" style={{ width: "auto" }} value={captions} onChange={(e) => setCaptions(e.target.value)}>
          {STYLE_PICKS.map((s) => <option key={s.id} value={s.id}>{s.id === board.captions.style ? `Like the reference: ${refStyle}` : s.name}</option>)}<option value="none">None</option></select></label>
        <div className="rcset"><span>Takes</span><div className="chips">{[1, 2].map((k) => <button key={k} className={takes === k ? "on" : ""} onClick={() => setTakes(k)} title={k === 2 ? "Two versions of each AI shot to pick from" : "One version of each AI shot"}>{k === 1 ? "One per shot" : "Two per shot"}</button>)}</div></div>
        <div className="rcset" style={{ alignItems: "flex-start" }}><span style={{ paddingTop: 6 }}>Pay with</span><PayWith value={pay} onChange={setPay} credits={credits !== undefined && ai.length ? `about ${cents(credits)} for ${ai.length} AI shot${ai.length === 1 ? "" : "s"}` : undefined} /></div>
      </div>

      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="row" style={{ gap: 12 }}>
        <button className="btn primary" disabled={busy} onClick={make}><Icon name="wand" size={14} />
          {!ai.length ? "Put it together" : `Make the shots${payNow === "credits" ? (credits !== undefined ? ` · about ${cents(credits)}` : "") : ` on my ${PROVIDER_NAME[payNow]} account`}`}</button>
        <span className="small dim">{ai.length ? `${seconds} s of AI video · about ${Math.max(3, Math.round(seconds / 6))} minutes. Graphics and your clips are free. Nothing is charged until you click.` : "Graphics and your clips are free."}</span>
        <span className="grow" />
        <button className="btn ghost small" disabled={busy} onClick={async () => { await save({ changes: { shots: plans }, action: "write" }); }}>Rewrite the words</button>
        {v.shots && <button className="btn ghost small" onClick={async () => { await save({ changes }); onShots(); }}>Shots →</button>}
      </div>
    </div>
  );
}

// The shots screen.
function ShotsScreen({ v, busy, save, onBoard, onCheck }: { v: RecreateView; busy: boolean; save: SaveFn; onBoard: () => void; onCheck: () => void }) {
  const { job, status, board } = v; const id = job.id; const plans = job.shots ?? [];
  const me = useCredits(); const each = me?.numbers ? me.prices?.["creatives.ad_video"] : undefined;
  const [err, setErr] = useState("");
  const st = (i: number): ShotState | undefined => v.shots?.find((x) => x.i === i);
  const ready = plans.filter((p) => p.how === "graphic" || st(p.i)?.takes.some((t) => t.state === "ready")).length;
  const shooting = status.stage === "shooting";
  const pay: Pay = job.pay ?? "credits";

  const redo = async (i: number) => {
    setErr("");
    let charged: string[] = [];
    if (pay === "credits") {
      const r = await payFor({ action: "creatives.ad_video", units: unitsFor(board!.shots[i], job.takes ?? 2), pay: "credits", ref: `recreate-${id}` });
      if (!r.ok) { setErr(r.message); return; }
      if (r.chargeId) charged = [`${i}:${r.chargeId}`];
    }
    const n = await save({ changes: { chargeIds: charged }, action: "shoot", shots: [i], takes: job.takes ?? 2, pay });
    if (!n) await Promise.all(charged.map((c) => refundCharge(c.split(":")[1])));
  };
  const pick = (i: number, k: number) => save({ changes: { shots: plans.map((p) => (p.i === i ? { ...p, pick: k } : p)) } });

  return (
    <div className="col" style={{ gap: 14 }}>
      <div className="row" style={{ gap: 12 }}>
        <b>Your shots</b><span className="small dim">{(job.takes ?? 2) > 1 ? "Two takes for each AI shot. Pick one, or redo it." : "Redo any AI shot you don't like."}</span>
        <span className="grow" /><span className="small"><b>{ready} of {plans.length} ready</b></span>
      </div>
      {shooting && <Progress s={status} text="AI shots take a few minutes each; they're made side by side." />}
      <div className="rcshots">
        {plans.map((p) => {
          const b = board!.shots[p.i]; const s = st(p.i);
          return (
            <div key={p.i} className="card col rcshot">
              {p.how === "graphic" ? <div className="rcgraphic"><b>{p.big || job.product}</b><span>{p.small}</span></div>
                : <div className="row" style={{ gap: 6 }}>
                  {(s?.takes.length ? s.takes : [{ state: shooting ? "making" : "failed" } as ShotState["takes"][number]]).map((t, k) => (
                    <div key={k} className={`rctake ${(p.pick ?? 0) === k && s?.takes.length && s.takes.length > 1 ? "on" : ""}`}>
                      {t.state === "ready" && t.file ? <video src={file(id, t.file.replace(/\.mp4$/, ""))} controls playsInline preload="metadata" />
                        : t.state === "making" ? <span className="rcwait"><span className="spin" />Making</span>
                        : <span className="rcwait tiny">{t.error ?? (p.how === "upload" ? "Add your clip on the storyboard" : "Not made yet")}</span>}
                      {s && s.takes.length > 1 && t.state === "ready" && <button className={`btn small ${(p.pick ?? 0) === k ? "primary" : ""}`} onClick={() => pick(p.i, k)}>Take {k + 1}{(p.pick ?? 0) === k ? " ✓" : ""}</button>}
                    </div>))}
                </div>}
              <b className="small">{p.i + 1} · {p.how === "graphic" ? "Graphic" : p.how === "upload" ? "Your clip" : KIND_LABEL[b.kind]}</b>
              <span className="tiny dim mkclamp">{p.line ? `“${p.line}”` : p.scene || b.seen}</span>
              {p.how === "ai" && !shooting && <button className="btn small" disabled={busy} style={{ alignSelf: "flex-start" }} onClick={() => redo(p.i)}>Redo this shot{pay === "credits" && each !== undefined ? ` · about ${cents(unitsFor(b, job.takes ?? 2) * each)}` : ""}</button>}
              {p.how === "graphic" && <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={onBoard}>Edit the words</button>}
            </div>
          );
        })}
      </div>
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="row" style={{ gap: 12 }}>
        <button className="btn ghost" onClick={onBoard}>← Storyboard</button>
        <button className="btn primary" disabled={busy || shooting} onClick={async () => { const n = await save({ action: "assemble" }); if (n) onCheck(); }}><Icon name="wand" size={14} />Put it together</button>
        <span className="small dim">Voice, captions, music and timing in the reference&rsquo;s rhythm. About a minute, free.</span>
      </div>
    </div>
  );
}

// Side by side with the reference.
function CheckScreen({ v, busy, save, onBoard, onShots }: { v: RecreateView; busy: boolean; save: SaveFn; onBoard: () => void; onShots: () => void }) {
  const { job, status, board } = v; const id = job.id; const plans = job.shots ?? [];
  const a = useRef<HTMLVideoElement>(null); const b = useRef<HTMLVideoElement>(null);
  if (status.stage === "assembling") return <Progress s={status} text="Cutting each shot to the reference's timing, drawing the graphics, adding captions and music." />;
  const both = () => { for (const r of [a, b]) if (r.current) { r.current.currentTime = 0; r.current.muted = r === a; void r.current.play(); } };
  const approve = async () => {
    const n = await save({ action: "approve" });
    if (!n?.job.saved) return;
    gtm.addMade([{ id: `rc-${id}-${n.status.n ?? 1}`, kind: "video", headline: job.product, brief: job.brief, size: "meta-9x16", key: n.job.saved.key, video: n.job.saved.video, refId: job.refAdId, refCompany: job.refCompany, state: "approved", at: new Date().toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) }]);
    act.notify("Approved · in Approved creatives", "/creatives/library");
  };
  return (
    <div className="col" style={{ gap: 14 }}>
      <div className="rccheck">
        <div className="col" style={{ gap: 10 }}>
          <div className="row" style={{ gap: 14, flexWrap: "wrap" }}>
            <figure className="rcfig"><figcaption className="tiny dim">{job.refCompany}&rsquo;s ad{board ? ` · ${mmss(board.duration)}` : ""}</figcaption><video ref={a} src={fileSrc(job.refVideo)} controls playsInline preload="metadata" /></figure>
            <figure className="rcfig"><figcaption className="tiny dim">Yours{status.seconds ? ` · ${mmss(status.seconds)}` : ""}</figcaption><video ref={b} src={file(id, "final", status.n)} poster={file(id, "poster", status.n)} controls playsInline preload="metadata" /></figure>
          </div>
          <button className="btn small" style={{ alignSelf: "flex-start" }} onClick={both}><Icon name="play" size={12} />Play both together</button>
        </div>
        <aside className="col" style={{ gap: 12 }}>
          <div className="card col" style={{ gap: 8 }}>
            <b className="small">How close it is</b>
            {(status.close ?? []).map((c) => <div key={c.key} className="rcclose small"><span style={{ color: c.ok ? "var(--ok)" : "var(--wn)" }}>{c.ok ? "✓" : "!"}</span><span><b>{c.label}</b> <span className="dim">{c.text}</span></span></div>)}
          </div>
          <div className="card col" style={{ gap: 6 }}>
            <b className="small">Shot by shot</b>
            {plans.map((p) => <div key={p.i} className="spread small"><span>{p.i + 1} · {p.how === "graphic" ? (p.big || "Graphic") : board ? KIND_LABEL[board.shots[p.i].kind] : ""}</span>
              {p.how === "ai" ? <button className="linkbtn" onClick={onShots}>Redo</button> : <button className="linkbtn" onClick={onBoard}>Edit</button>}</div>)}
          </div>
          <div className="col" style={{ gap: 8 }}>
            {job.approvedAt ? <span className="vidstage ok" style={{ alignSelf: "flex-start" }}>Approved · in Approved creatives</span>
              : <button className="btn primary" disabled={busy || status.stage !== "ready"} onClick={approve}>Approve</button>}
            <button className="btn" onClick={onBoard}>Make a second version</button>
            <a className="btn ghost" href={`${file(id, "final")}&download=1`}>Download</a>
          </div>
        </aside>
      </div>
    </div>
  );
}
