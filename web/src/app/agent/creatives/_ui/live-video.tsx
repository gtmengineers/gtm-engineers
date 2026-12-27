"use client";
import { tx, msg, t, tn } from "@/lib/i18n";

// Video on a real company's own recordings, in the new look: Talking-head video, Webinar clips, Recreate a video ad
// (/api/video). The customer's own Claude Code or Codex does the work on this computer, following our recipe; the app
// only uploads the recording, shows the plan to approve (review 1) and the clips to approve (review 2). Footage kinds
// cost nothing here; Recreate films its shots on the customer's own fal or Higgsfield key. Only for a signed-in
// company (live-resolve.tsx). The presenter panel (live-presenter.tsx) shares the gate, key row and player.
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { RiLoader4Line } from "@remixicon/react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { PROVIDER_NAME } from "@/lib/ad-pay";
import { createVideo, deleteVideo, isShotPlan, retryUpload, uploadVideo, useVideo, useVideos, useVideoUpload, videoAct, videoRunning, type CutPlan, type ShotPlan, type Video, type VideoClip, type VideoKind, type VideoPay } from "@/lib/creatives-live";
import { useGtm } from "@/lib/gtm";
import { everyVisible } from "@/lib/poll";
import { Group, PanelTitle, Primary, Row, StepLine, Toggle } from "../../linkedin/_shared/panels";
import { Done, Warn } from "../../linkedin/_shared/cards";

type FootageKind = Exclude<VideoKind, "presenter">;
type Shape = "9:16" | "1:1" | "16:9";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const Grey = ({ children }: { children: ReactNode }) => <p className="px-1 text-body-2-regular text-text-tertiary">{children}</p>;
const Spin = () => <RiLoader4Line className="size-4 shrink-0 animate-spin motion-reduce:animate-none" aria-hidden />;
const Slim = ({ pct }: { pct: number }) => <span className="block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500 transition-[width]" style={{ width: `${Math.max(2, Math.min(100, pct))}%` }} /></span>;
const Field = ({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) => <label className="flex flex-col gap-1"><span className="text-body-2-medium text-text-secondary" title={(hint ? (hint ? (hint ? (hint ? tx(hint) : hint) : hint) : hint) : hint)}>{tx(label)}</span>{children}</label>;

/** Small segmented choice (Size, Pace, How many clips). */
function Seg<T extends string | number>({ label, value, onChange, items }: { label: string; value: T; onChange: (v: T) => void; items: [T, string, string?][] }) {
  return (
    <span role="group" aria-label={tx(label)} className="flex flex-wrap justify-end gap-1">
      {items.map(([k, l, hint]) => <button key={String(k)} type="button" aria-pressed={value === k} title={(hint ? (hint ? (hint ? (hint ? tx(hint) : hint) : hint) : hint) : hint)} onClick={() => onChange(k)} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border", value === k ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>{tx(l)}</button>)}
    </span>
  );
}

const KIND: Record<FootageKind, { base: string; title: string; sub: string; group: string; file: string; fileHint?: string; upload: string; make: string; list: string }> = {
  talk: { base: "video", title: msg("Talking-head video"), sub: msg("Your recording, cut tight with captions in your brand color"), group: msg("New video"), file: msg("Recording"), upload: msg("Upload recording"), make: msg("Make the video"), list: msg("Your videos") },
  webinar: { base: "webinar", title: msg("Webinar clips"), sub: msg("The best short clips from a long recording"), group: msg("New clips"), file: msg("Recording"), upload: msg("Upload recording"), make: msg("Make the clips"), list: msg("Your recordings") },
  recreate: { base: "recreate", title: msg("Recreate a video ad"), sub: msg("Your product, in the shape of an ad that works"), group: msg("New ad"), file: msg("Ad to study"), fileHint: msg("It's only studied, never copied or kept"), upload: msg("Upload ad"), make: msg("Make the ad"), list: msg("Your ads") },
};
const SHAPES: [Shape, string, string][] = [["9:16", "9:16", msg("Tall · Reels, Shorts, TikTok")], ["1:1", "1:1", msg("Square · feeds")], ["16:9", "16:9", msg("Wide · YouTube, websites")]];
const num = "h-9 w-20 rounded-lg bg-background-primary-default px-2.5 text-end text-body-2-regular tabular-nums text-text-primary ring-1 ring-border-button-default outline-none focus:ring-2 focus:ring-accent-500";
const STEPS = [msg("Upload"), msg("Plan"), msg("Your OK"), msg("Make"), msg("Review")];
const AT: Record<string, number> = { uploading: 0, planning: 1, plan: 2, making: 3, review: 4, approved: 4 };

export const clock = (s: number) => { const t = Math.max(0, Math.round(s)); return `${Math.floor(t / 60)}:${String(t % 60).padStart(2, "0")}`; };
const mb = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(n / 1e6))} MB`);
const pctOf = (a: number, b: number) => (b > 0 ? Math.min(100, Math.round((a / b) * 100)) : 0);
const hex = (c?: string) => { const m = c?.trim().match(/^#?([0-9a-f]{3}|[0-9a-f]{6})$/i); if (!m) return undefined; const h = m[1]!; return `#${(h.length === 3 ? h.split("").map((x) => x + x).join("") : h).toLowerCase()}`; };
const download = (href: string, name: string) => { const a = document.createElement("a"); a.href = href; a.download = name; document.body.appendChild(a); a.click(); a.remove(); };
const saveClip = (c: VideoClip, name: string) => download(`${c.video}${c.video.includes("?") ? "&" : "?"}download=1`, `${(c.title || name || "video").replace(/\.[a-z0-9]+$/i, "").replace(/\W+/g, "-").slice(0, 40)}.mp4`);

/** The company's name and main brand color, for captions and graphics. */
export function useVideoBrand(): { name: string; color?: string } {
  const b = useGtm().creatives.brand; const color = hex(b?.colors[0]);
  const name = b?.logoText || liveCompany()?.name || "";
  return color ? { name, color } : { name };
}

/** A short status for a video in a list. */
export function videoStatus(v: Video): string {
  const p = v.pct != null ? ` · ${Math.round(v.pct)}%` : "";
  switch (v.stage) {
    case "uploading": return t("Uploading…");
    case "planning": return t("Planning{p}", { p });
    case "plan": return t("Plan ready");
    case "making": return t("Making{p}", { p });
    case "review": { const n = v.clips.filter((c) => c.state === "ready").length; return v.kind === "webinar" ? tn(n, "{count} clip to review", "{count} clips to review") : t("Ready to review"); }
    case "approved": return t("Approved");
    default: return t("Failed");
  }
}

/** No AI on this computer yet: the one step that turns video on. */
export function AiGate() {
  const { openSettings } = useFrame();
  return <Group><Row label={t("Connect Claude Code or Codex to make videos")} sub={t("Your own Claude or ChatGPT plan does the work on this computer")} value={<Primary label={t("Open Your AI")} onClick={() => openSettings("ai")} />} /></Group>;
}

/** Paid kinds: who is billed, or the key to add first. Never an amount. */
export function PayLine({ pay, to }: { pay: VideoPay; to: string }) {
  const { openArtifact } = useFrame();
  if (pay) return <Grey>{t("Billed by {value1} to your account", { value1: PROVIDER_NAME[pay] })}</Grey>;
  return <Group><Row label={t("Add your fal or Higgsfield key to {to}", { to })} value={<Primary label={t("Add key")} variant="secondary" title={t("Settings › Pictures")} onClick={() => openArtifact("pays")} />} /></Group>;
}

const RATIO: Record<string, [string, string]> = { "9:16": ["9 / 16", "max-w-[300px]"], "1:1": ["1 / 1", "max-w-[420px]"], "16:9": ["16 / 9", "max-w-[640px]"] };
/** A finished clip in its own shape. */
export function Player({ clip, shape, fill }: { clip: Pick<VideoClip, "video" | "cover">; shape: string; fill?: boolean }) {
  const [ratio, max] = RATIO[shape] ?? RATIO["9:16"]!;
  return <video src={clip.video} poster={clip.cover || undefined} controls playsInline preload="metadata" className={cx("w-full rounded-xl bg-black", !fill && max)} style={{ aspectRatio: ratio }} />;
}

/** While the AI plans or makes: the step in plain words and a slim bar. */
export function Progress({ v }: { v: Pick<Video, "stage" | "step" | "pct" | "tools_ready"> }) {
  return (
    <div className="flex flex-col gap-2 px-1">
      <p className="flex items-center gap-2 text-body-regular text-text-primary"><Spin />{v.step ?? (v.stage === "planning" ? t("Planning…") : t("Making…"))}{v.pct != null ? <span className="text-text-tertiary tabular-nums">· {Math.round(v.pct)}%</span> : null}</p>
      <Slim pct={v.pct ?? 2} />
      {!v.tools_ready && <p className="text-body-2-regular text-text-tertiary">{t("First video on this computer: getting the video tools, a few minutes, one time")}</p>}
    </div>
  );
}

/** "Ask for a change": one line, sent to the AI, which plans again. */
function Change({ busy, onSend }: { busy: boolean; onSend: (note: string) => void }) {
  const [open, setOpen] = useState(false); const [note, setNote] = useState("");
  const send = () => { if (note.trim().length >= 3 && !busy) onSend(note.trim()); };
  if (!open) return <Primary label={t("Ask for a change")} variant="secondary" title={t("Your AI plans it again with your note")} onClick={() => setOpen(true)} />;
  return (
    <div className="flex w-full flex-wrap items-center gap-2">
      <input autoFocus aria-label={t("What to change")} placeholder={t("What to change")} value={note} onChange={(e) => setNote(e.target.value)} onKeyDown={(e) => e.key === "Enter" && send()} className={cx(input, "min-w-48 flex-1")} />
      <Primary busy={!!busy} label={busy ? t("Sending…") : t("Send change")} variant="secondary" disabled={busy || note.trim().length < 3} onClick={send} />
      <Primary label={t("Cancel")} variant="ghost" onClick={() => setOpen(false)} />
    </div>
  );
}

/* ================================================================ The panel: start one, or one video */

export function LiveVideo({ kind, id, note: firstNote }: { kind: FootageKind; id?: string; /** Filled in from the chat. */ note?: string }) {
  return id ? <Job key={id} kind={kind} id={id} /> : <Start kind={kind} firstNote={firstNote} />;
}

/** A talking head needs the person's own recording: never a dead end. The other kinds of video, and an
 *  ad that needs no footage, are one click away. */
function WayOut({ kind }: { kind: FootageKind }) {
  const { openArtifact } = useFrame();
  if (kind !== "talk") return null;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 px-1 text-body-2-regular text-text-secondary">
      <button type="button" className="cursor-pointer underline underline-offset-2" onClick={() => openArtifact("make:video")}>{t("‹ Other kinds of video")}</button>
      <span aria-hidden>·</span>
      <span>{t("No footage?")} <button type="button" className="cursor-pointer underline underline-offset-2" onClick={() => openArtifact("make:new:video_ad")}>{t("Make an ad instead")}</button></span>
    </div>
  );
}

function Start({ kind, firstNote }: { kind: FootageKind; firstNote?: string }) {
  const k = KIND[kind]; const { openArtifact } = useFrame(); const { d, err, setErr, load } = useVideos(kind); const brand = useVideoBrand();
  const pick = useRef<HTMLInputElement>(null);
  const [file, setFile] = useState<File | null>(null); const [shape, setShape] = useState<Shape>("9:16"); const [pace, setPace] = useState<"tight" | "natural">("tight");
  const [captions, setCaptions] = useState(true); const [note, setNote] = useState(firstNote ?? ""); const [clips, setClips] = useState("5"); const [min, setMin] = useState("30"); const [max, setMax] = useState("60");
  const [topic, setTopic] = useState(""); const [product, setProduct] = useState(""); const [audience, setAudience] = useState(""); const [busy, setBusy] = useState(false);
  if (!d) return <div className="flex flex-col gap-3"><PanelTitle title={k.title} sub={k.sub} /><WayOut kind={kind} />{err ? <LoadFailed what={t("your videos")} onRetry={() => { setErr(""); void load(); }} /> : <Skeleton rows={3} />}</div>;
  const needs = !file ? t("Choose the {value1} first", { value1: kind === "recreate" ? "ad" : "recording" }) : kind === "recreate" && product.trim().length < 3 ? t("Say what you sell")
    : kind === "webinar" && !(Number.isInteger(+clips) && +clips >= 1) ? t("Type how many clips, 1 or more") : kind === "webinar" && !(+min >= 2 && +max >= +min) ? t("Type the shortest and longest clip in seconds, 2 or more") : undefined;
  const go = async () => {
    if (!file || needs) return;
    setBusy(true); setErr("");
    try {
      const j = await createVideo({ kind, name: file.name, size: file.size, shape, pace, captions: kind === "recreate" ? true : captions, brand,
        ...(kind === "webinar" ? { clips: +clips, clip_min: +min, clip_max: +max, topic: topic.trim() } : {}), ...(kind === "talk" ? { note: note.trim() } : {}), ...(kind === "recreate" ? { product: product.trim(), audience: audience.trim() } : {}) });
      void uploadVideo(j.id, file, j.partBytes ?? 8 * 1024 * 1024);
      openArtifact(`${k.base}:${j.id}`);
    } catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  const list = d.videos.length > 0 && (
    <Group title={`${k.list} · ${d.videos.length}`}>
      {d.videos.map((v) => <Row key={v.id} label={v.name} sub={new Date(v.created_at).toLocaleDateString("en-US", { month: "short", day: "numeric" })} value={<span className="flex items-center gap-1.5 text-body-2-regular text-text-secondary">{videoRunning(v) && <Spin />}{videoStatus(v)}</span>} onClick={() => openArtifact(`${k.base}:${v.id}`)} />)}
    </Group>);
  if (!d.ai.ready) return <div className="flex flex-col gap-4"><PanelTitle title={k.title} sub={k.sub} /><WayOut kind={kind} />{err && <Warn>{tx(err)}</Warn>}<AiGate />{list}</div>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={k.title} sub={k.sub} right={<Primary busy={!!busy} label={busy ? t("Starting…") : k.upload} disabled={busy || !!needs} title={needs} onClick={() => void go()} />} />
      <WayOut kind={kind} />
      {err && <Warn>{tx(err)}</Warn>}
      <Group title={k.group}>
        <Row label={<span title={k.fileHint}>{k.file}</span>} sub={file ? `${file.name} · ${mb(file.size)}` : k.fileHint ?? t("A video file from this computer")}
          value={<><input ref={pick} type="file" accept="video/*" aria-label={k.file} className="sr-only" tabIndex={-1} onChange={(e) => { setFile(e.target.files?.[0] ?? null); setErr(""); }} /><Primary label={file ? t("Change file") : t("Choose file")} variant="secondary" onClick={() => pick.current?.click()} /></>} />
        {kind === "recreate" && <div className="flex flex-col gap-2 p-1 pe-3 pb-2">
          <Field label={t("What you sell")}><AutoTextarea aria-label={t("What you sell")} value={product} onChange={(e) => setProduct(e.target.value)} placeholder={t("The product, and the one thing it does best")} className={cx(input, "min-h-20 resize-none")} /></Field>
          <Field label={t("Who it's for")}><input aria-label={t("Who it's for")} value={audience} onChange={(e) => setAudience(e.target.value)} placeholder={t("Optional")} className={input} /></Field>
        </div>}
        {kind === "webinar" && <Row label={t("How many clips")} value={<input type="number" min={1} step={1} aria-label={t("How many clips")} className={num} value={clips} onChange={(e) => setClips(e.target.value)} />} />}
        {kind === "webinar" && <Row label={t("Clip length")} value={<span className="flex items-center gap-2 text-body-2-regular text-text-secondary"><input type="number" min={2} aria-label={t("Shortest clip in seconds")} className={num} value={min} onChange={(e) => setMin(e.target.value)} />{t("to")}<input type="number" min={2} aria-label={t("Longest clip in seconds")} className={num} value={max} onChange={(e) => setMax(e.target.value)} />{t("seconds")}</span>} />}
        <Row label={t("Size")} value={<Seg label={t("Size")} value={shape} onChange={setShape} items={SHAPES} />} />
        {kind === "talk" && <Row label={t("Pace")} value={<Seg label={t("Pace")} value={pace} onChange={setPace} items={[["tight", t("Tight"), t("Pauses and filler words cut out")], ["natural", t("Natural"), t("Only the long pauses cut")]]} />} />}
        {kind !== "recreate" && <Row label={t("Captions")} sub={t("In your brand color")} value={<Toggle label={t("Captions")} on={captions} onChange={setCaptions} />} />}
        {kind === "talk" && <div className="p-1 pe-3 pb-2"><input aria-label={t("Anything to keep in or leave out")} value={note} onChange={(e) => setNote(e.target.value)} placeholder={t("Anything to keep in or leave out (optional)")} className={input} /></div>}
        {kind === "webinar" && <div className="p-1 pe-3 pb-2"><input aria-label={t("Topic to look for")} value={topic} onChange={(e) => setTopic(e.target.value)} placeholder={t("Topic to look for (optional)")} className={input} /></div>}
      </Group>
      {kind === "recreate" && <PayLine pay={d.pay} to={t("film the shots")} />}
      {list}
    </div>
  );
}

type Frame = (right: ReactNode, body: ReactNode) => ReactNode;
type Act = (key: string, body: object) => Promise<boolean>;
type StageProps = { v: Video; busy: string; act: Act; frame: Frame };

function Job({ kind, id }: { kind: FootageKind; id: string }) {
  const { openArtifact, closeArtifact } = useFrame(); const { v, setV, err, setErr, load } = useVideo(id); const up = useVideoUpload(id);
  const [busy, setBusy] = useState(""); const [ask, setAsk] = useState(false);
  // The last piece is in: the plan starts by itself, so look until the video says so.
  const landed = !!up?.done && v?.stage === "uploading";
  useEffect(() => { if (up?.done) void load(); }, [up?.done, load]);
  useEffect(() => { if (!landed) return; return everyVisible(() => { void load(); }, 3000); }, [landed, load]);
  const vk: FootageKind = v && v.kind !== "presenter" ? v.kind : kind; const k = KIND[vk];
  const back = () => openArtifact(k.base);
  if (!v) return <div className="flex flex-col gap-3"><PanelTitle title={k.title} />{err ? <><LoadFailed what={t("this video")} onRetry={() => { setErr(""); void load(); }} /><div className="px-1"><Primary label={t("Open all videos")} variant="ghost" onClick={back} /></div></> : <Skeleton rows={3} />}</div>;
  const act: Act = async (key, body) => { setBusy(key); setErr(""); try { setV(await videoAct(id, body)); setBusy(""); return true; } catch (e) { setErr((e as Error).message); setBusy(""); return false; } };
  const remove = async () => { setBusy("delete"); setErr(""); try { await deleteVideo(id); closeArtifact(`${k.base}:${id}`); back(); } catch (e) { setErr((e as Error).message); setBusy(""); } };
  const sending = v.stage === "uploading" && !!up && !up.error;
  const at = v.stage === "failed" ? AT[v.failed_stage ?? ""] ?? 1 : AT[v.stage] ?? 0;
  const last = v.said?.[v.said.length - 1];
  const frame: Frame = (right, body) => (
    <div className="flex flex-col gap-4">
      <PanelTitle title={v.name} sub={[k.title, v.choices.shape, v.duration ? clock(v.duration) : ""].filter(Boolean).join(" · ")} right={right} />
      {err && <Warn>{tx(err)}</Warn>}
      <StepLine steps={STEPS} at={at} />
      {body}
      {last && v.stage !== "failed" && <Grey>{t("Your last change: “{last}”", { last })}</Grey>}
      <div className="flex flex-wrap items-center gap-1 px-1">
        <Primary label={t("Open all videos")} variant="ghost" onClick={back} />
        {!sending && !videoRunning(v) && (ask
          ? <><Primary busy={busy === "delete"} label={busy === "delete" ? t("Deleting…") : t("Delete it for good")} variant="secondary" disabled={!!busy} onClick={() => void remove()} /><Primary label={t("Keep it")} variant="ghost" onClick={() => setAsk(false)} /></>
          : <Primary label={t("Delete video")} variant="ghost" onClick={() => setAsk(true)} />)}
      </div>
    </div>
  );
  const p: StageProps = { v, busy, act, frame };
  const change = (note: string) => void act("change", { action: "change", note });
  switch (v.stage) {
    case "uploading": {
      if (up && !up.error) { const pc = pctOf(up.received, up.size); return frame(undefined, <div className="flex flex-col gap-2 px-1"><p className="flex items-center gap-2 text-body-regular text-text-primary"><Spin />{up.done ? t("Starting the plan") : <>{t("Uploading")} <span className="text-text-tertiary tabular-nums">· {pc}%</span></>}</p><Slim pct={pc} /><p className="text-body-2-regular text-text-tertiary">{t("{value1} of {value2} · keep the app open", { value1: mb(up.received), value2: mb(up.size) })}</p></div>); }
      if (up?.error) return frame(<Primary label={t("Try again")} onClick={() => { if (!retryUpload(id)) setErr(t("Choose the recording again to start over")); }} />, <Warn>{(up.error ? (up.error ? (up.error ? (up.error ? tx(up.error) : up.error) : up.error) : up.error) : up.error)}</Warn>);
      return frame(undefined, <Warn>{t("The upload stopped before it finished ({value1}%). Delete it and upload the recording again.", { value1: pctOf(v.received, v.size) })}</Warn>);
    }
    case "planning": case "making": return frame(undefined, <Progress v={v} />);
    case "plan": {
      const key = `${v.id}:${v.said?.length ?? 0}`;
      if (isShotPlan(v.plan)) return <ShotsPlan key={key} {...p} plan={v.plan} onChange={change} />;
      if (!v.plan?.clips.length) return frame(undefined, <><Grey>{t("The plan came back empty.")}</Grey><div className="px-1"><Change busy={busy === "change"} onSend={change} /></div></>);
      return vk === "webinar" ? <ClipsPlan key={key} {...p} plan={v.plan} onChange={change} /> : <TalkPlan key={key} {...p} plan={v.plan} onChange={change} />;
    }
    case "review": case "approved":
      if (!v.clips.length) return frame(undefined, <Grey>{t("Nothing to show yet.")}</Grey>);
      return vk === "webinar" ? <ClipsReview {...p} onChange={change} /> : <OneReview {...p} onChange={vk === "talk" ? change : undefined} />;
    default:
      return frame(<Primary busy={busy === "retry"} label={busy === "retry" ? t("Starting…") : t("Try again")} disabled={!!busy} onClick={() => void act("retry", { action: "retry" })} />, <Warn>{tx(v.error ?? t("It didn't finish. Try again."))}</Warn>);
  }
}

/* ================================================================ Review 1: the plan */

const Words = ({ text }: { text: string }) => <p className="max-h-56 overflow-y-auto rounded-xl bg-background-primary-default p-3 text-body-2-regular whitespace-pre-line text-text-secondary ring-1 ring-separator-border">{text}</p>;
const PlanNotes = ({ plan }: { plan: CutPlan }) => (<>
  {plan.fixes.length > 0 && <Row label={t("Word fixes")} sub={plan.fixes.map((f) => `${f.heard} → ${f.meant}`).join(" · ")} />}
  {plan.notes && <Row label={t("Notes")} sub={plan.notes} />}
</>);

function TalkPlan({ v, plan, busy, act, frame, onChange }: StageProps & { plan: CutPlan; onChange: (note: string) => void }) {
  const c = plan.clips[0]!; const [title, setTitle] = useState(c.title); const [hook, setHook] = useState(c.hook);
  const from = v.duration ?? c.end - c.start;
  return frame(
    <Primary busy={busy === "approve"} label={busy === "approve" ? t("Starting…") : t("Make the video")} disabled={!!busy || !title.trim()} title={title.trim() ? undefined : t("Add a title")} onClick={() => void act("approve", { action: "approve_plan", clips: [{ title: title.trim(), hook: hook.trim(), keep: true }] })} />,
    <>
      <Group title={t("The plan")}>
        <div className="flex flex-col gap-2 p-1 pe-3 pb-2">
          <Field label={t("Title")}><input aria-label={t("Title")} value={title} onChange={(e) => setTitle(e.target.value)} className={input} /></Field>
          <Field label={t("Hook")} hint={t("On screen for the first 3 seconds")}><input aria-label={t("Hook")} title={t("On screen for the first 3 seconds")} value={hook} onChange={(e) => setHook(e.target.value)} className={input} /></Field>
        </div>
        <Row label={t("Length")} sub={c.why || undefined} value={`${clock(from)} → ${clock(c.seconds)}`} />
        <PlanNotes plan={plan} />
        <div className="flex flex-col gap-1 p-1 pe-3 pb-3"><span className="text-body-2-medium text-text-secondary">{t("Words kept")}</span><Words text={c.text} /></div>
      </Group>
      <div className="px-1"><Change busy={busy === "change"} onSend={onChange} /></div>
    </>);
}

function ClipsPlan({ plan, busy, act, frame, onChange }: StageProps & { plan: CutPlan; onChange: (note: string) => void }) {
  const [rows, setRows] = useState(() => plan.clips.map((c) => ({ title: c.title, hook: c.hook, keep: c.keep ?? true })));
  const set = (i: number, p: Partial<{ title: string; hook: string; keep: boolean }>) => setRows(rows.map((r, j) => (j === i ? { ...r, ...p } : r)));
  const n = rows.filter((r) => r.keep).length;
  return frame(
    <Primary busy={busy === "approve"} label={busy === "approve" ? t("Starting…") : tn(n, "Make {count} clip", "Make {count} clips")} disabled={!!busy || n === 0} title={n ? undefined : t("Keep at least one clip")} onClick={() => void act("approve", { action: "approve_plan", clips: rows.map((r) => ({ title: r.title.trim(), hook: r.hook.trim(), keep: r.keep })) })} />,
    <>
      <Group title={t("The plan · {value1} clips", { value1: plan.clips.length })}>
        {plan.clips.map((c, i) => { const r = rows[i]!; return (
          <div key={c.n} className={cx("flex gap-3 border-b border-separator-border py-3 pe-3 last:border-b-0", !r.keep && "opacity-60")}>
            <input type="checkbox" aria-label={t("Keep clip {n}", { n: c.n })} title={t("Make this clip")} checked={r.keep} onChange={(e) => set(i, { keep: e.target.checked })} className="mt-3 size-4 shrink-0 cursor-pointer accent-accent-500" />
            <div className="flex min-w-0 flex-1 flex-col gap-2">
              <input aria-label={t("Clip {n} title", { n: c.n })} value={r.title} onChange={(e) => set(i, { title: e.target.value })} className={input} />
              <input aria-label={t("Clip {n} hook", { n: c.n })} title={t("On screen for the first 3 seconds")} placeholder={t("Hook")} value={r.hook} onChange={(e) => set(i, { hook: e.target.value })} className={input} />
              <p className="text-body-2-regular text-text-secondary tabular-nums">{t("{value1} · starts {value2}", { value1: clock(c.seconds), value2: clock(c.start) })}</p>
              {c.why && <p className="text-body-2-regular text-text-tertiary">{c.why}</p>}
              {c.text && <details><summary className="cursor-pointer text-body-2-medium text-text-secondary">{t("Words")}</summary><div className="pt-2"><Words text={c.text} /></div></details>}
            </div>
          </div>); })}
        <PlanNotes plan={plan} />
      </Group>
      <div className="px-1"><Change busy={busy === "change"} onSend={onChange} /></div>
    </>);
}

/** Recreate's storyboard: why the ad works, then each shot with what it shows, says and puts on screen. */
function ShotsPlan({ plan, busy, act, frame, onChange }: StageProps & { plan: ShotPlan; onChange: (note: string) => void }) {
  const { d, load } = useVideos("recreate"); const pay = d?.pay ?? null; const waitKey = !!d && !d.pay;
  // Back from adding a key: the button wakes by itself.
  useEffect(() => { if (!waitKey) return; return everyVisible(() => { void load(); }, 8000); }, [waitKey, load]);
  const [shots, setShots] = useState(() => plan.shots.map((s) => ({ shows: s.shows, says: s.says, onscreen: s.onscreen })));
  const set = (i: number, p: Partial<{ shows: string; says: string; onscreen: string }>) => setShots(shots.map((s, j) => (j === i ? { ...s, ...p } : s)));
  return frame(
    <Primary busy={busy === "approve"} label={busy === "approve" ? t("Starting…") : t("Make the ad")} disabled={!!busy || !pay} title={!d ? undefined : pay ? undefined : t("Add your fal or Higgsfield key first")} onClick={() => void act("approve", { action: "approve_plan", shots })} />,
    <>
      {d && <PayLine pay={pay} to={t("film the shots")} />}
      <Group title={t("The ad you uploaded")}>
        <Row label={t("Why it works")} sub={plan.reference.why} value={clock(plan.reference.seconds)} />
        {plan.reference.hook && <Row label={t("Its hook")} sub={plan.reference.hook} />}
        {plan.notes && <Row label={t("Notes")} sub={plan.notes} />}
      </Group>
      {plan.shots.map((s, i) => (
        <Group key={s.n} title={t("Shot {n} · {value1} s", { n: s.n, value1: Math.round(s.seconds) })}>
          <div className="flex flex-col gap-2 p-1 pe-3 pb-3">
            <Field label={t("Shows")}><AutoTextarea aria-label={t("Shot {n} shows", { n: s.n })} value={shots[i]!.shows} onChange={(e) => set(i, { shows: e.target.value })} className={cx(input, "resize-none")} /></Field>
            <Field label={t("Says")}><AutoTextarea aria-label={t("Shot {n} says", { n: s.n })} value={shots[i]!.says} onChange={(e) => set(i, { says: e.target.value })} className={cx(input, "resize-none")} /></Field>
            <Field label={t("On screen")}><input aria-label={t("Shot {n} on screen", { n: s.n })} value={shots[i]!.onscreen} onChange={(e) => set(i, { onscreen: e.target.value })} className={input} /></Field>
          </div>
        </Group>))}
      <div className="px-1"><Change busy={busy === "change"} onSend={onChange} /></div>
    </>);
}

/* ================================================================ Review 2: the clips */

function OneReview({ v, busy, act, frame, onChange }: StageProps & { onChange?: (note: string) => void }) {
  const c = v.clips[0]!; const ok = c.state === "approved";
  return frame(
    ok ? <Done onUndo={() => void act("undo", { action: "unapprove_clip", n: c.n })}>{t("Approved")}</Done>
      : <Primary busy={busy === "ok"} label={busy === "ok" ? t("Approving…") : t("Approve video")} disabled={!!busy} onClick={() => void act("ok", { action: "approve_clip", n: c.n })} />,
    <>
      {c.note && <Warn>{c.note}</Warn>}
      <div className="flex justify-center px-1"><Player clip={c} shape={v.choices.shape} /></div>
      <div className="flex flex-wrap items-center gap-2 px-1">
        <Primary label={t("Download video")} variant="secondary" onClick={() => saveClip(c, v.name)} />
        {onChange && <Change busy={busy === "change"} onSend={onChange} />}
      </div>
    </>);
}

function ClipsReview({ v, busy, act, frame, onChange }: StageProps & { onChange: (note: string) => void }) {
  const ready = v.clips.filter((c) => c.state === "ready");
  const all = async () => { for (const c of ready) if (!(await act("all", { action: "approve_clip", n: c.n }))) return; };
  return frame(
    ready.length > 1 ? <Primary busy={busy === "all"} label={busy === "all" ? t("Approving…") : t("Approve all clips")} disabled={!!busy} onClick={() => void all()} />
      : ready.length === 0 ? <Done>{t("All approved")}</Done> : undefined,
    <>
      <div className={cx("grid gap-3 px-1", v.choices.shape === "16:9" ? "grid-cols-1 lg:grid-cols-2" : "grid-cols-2 lg:grid-cols-3")}>
        {v.clips.map((c) => (
          <div key={c.n} className="flex min-w-0 flex-col gap-1.5">
            <Player clip={c} shape={v.choices.shape} fill />
            <span className="line-clamp-2 px-0.5 text-body-2-medium text-text-primary" title={c.hook || undefined}>{c.title}</span>
            <span className="px-0.5 text-caption-1-regular text-text-tertiary tabular-nums">{clock(c.seconds)}</span>
            {c.note && <Warn>{c.note}</Warn>}
            <span className="flex flex-wrap items-center gap-1">
              {c.state === "approved" ? <Done onUndo={() => void act(`u${c.n}`, { action: "unapprove_clip", n: c.n })}>{t("Approved")}</Done>
                : <Primary busy={busy === `a${c.n}`} label={t("Approve clip")} variant="secondary" disabled={!!busy} onClick={() => void act(`a${c.n}`, { action: "approve_clip", n: c.n })} />}
              <Primary label={t("Download clip")} variant="ghost" onClick={() => saveClip(c, v.name)} />
            </span>
          </div>))}
      </div>
      <div className="px-1"><Change busy={busy === "change"} onSend={onChange} /></div>
    </>);
}
