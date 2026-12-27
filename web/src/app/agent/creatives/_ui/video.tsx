"use client";
import { tx, t } from "@/lib/i18n";

// Creatives' video screens: Recreate a video ad (large view: reference beside storyboard, shots, check), the video editor
// (large view: Look · Your clip · Storyboard · Edit and download), Presenter video, the finished Video, Webinar clips.
// Stills are CC BY footage (public/video/fx, credit shown) and Unsplash portraits.
import { RiCheckLine, RiDownloadLine, RiErrorWarningLine, RiLoader4Line, RiLockLine, RiPlayFill, RiScissorsLine, RiUpload2Line } from "@remixicon/react";
import { useRef, useState, type ReactNode } from "react";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, Primary, Row, StepLine, Toggle } from "../../linkedin/_shared/panels";
import { Line, Warn } from "../../linkedin/_shared/cards";
import { useView } from "@/components/agent-ui/kit";

import type { CrVideoView } from "@/contracts/creatives";

const useVideo = () => useView("creatives.video").data?.summary;
import { ViewHead, PhoneNote, Then } from "./make";

/** Pick a file, then open the screen that comes next (the demo uploads nothing). */
function UploadButton({ label, accept, next }: { label: string; accept: string; next: string }) {
  const { openArtifact } = useFrame();
  const pick = useRef<HTMLInputElement>(null);
  return <><input ref={pick} type="file" accept={accept} hidden onChange={(e) => { if (e.target.files?.length) openArtifact(next, { expand: true }); e.target.value = ""; }} /><Primary label={tx(label)} variant="secondary" onClick={() => pick.current?.click()} /></>;
}

/** Copy a line of text, with a Copied state. */
function CopyText({ text }: { text: string }) {
  const [ok, setOk] = useState(false);
  return <Quiet onClick={() => { void navigator.clipboard.writeText(text).then(() => { setOk(true); window.setTimeout(() => setOk(false), 1500); }); }}>{ok ? t("Copied") : t("Copy")}</Quiet>; // ui-timer: the Copied label
}

export function Credit() { const V = useVideo(); return V ? <p className="px-1 text-caption-1-regular text-text-tertiary">{V.credit}</p> : null; }

/** A vertical video frame with a caption the way short videos set it (bold, boxed). */
export function Frame({ img, caption, small, play, dim, className }: { img: string; caption?: string; small?: boolean; play?: boolean; dim?: boolean; className?: string }) {
  return (
    <div className={cx("relative aspect-[9/16] w-full overflow-hidden rounded-xl bg-black", className)} style={{ containerType: "inline-size" }}>
      {/* eslint-disable-next-line @next/next/no-img-element */}
      <img src={img} alt="" className={cx("absolute inset-0 size-full object-cover", dim && "opacity-50")} />
      {caption && <span className="absolute inset-x-[8%] bottom-[18%] text-center"><span className="box-decoration-clone rounded bg-[#1e2a5a] px-[3cqw] py-[1cqw] font-extrabold tracking-tight text-white uppercase" style={{ fontSize: small ? "7cqw" : "8cqw", lineHeight: 1.5 }}>{caption}</span></span>}
      {play && <span className="absolute inset-0 m-auto flex size-[18cqw] items-center justify-center rounded-full bg-white/85 text-[#111]"><RiPlayFill className="size-[9cqw]" aria-label={t("Play")} /></span>}
    </div>
  );
}

// ------------------------------------------------------------------ Recreate a video ad
export function Recreate({ variant = "storyboard" }: { variant?: string }) {
  const V = useVideo();
  const { openArtifact } = useFrame();
  const [take, setTake] = useState<1 | 2 | null>(null);
  const go = (v: string) => () => openArtifact(`recreate:${v}`, { expand: true });
  if (!V) return null;
  const SHOTS = V.shots;
  const at = variant === "card" || variant === "storyboard" || variant === "reading" ? 0 : variant === "shooting" || variant === "takes" || variant === "shot-failed" ? 1 : 2;
  if (variant === "empty") return <><ViewHead title={t("Recreate a video ad")} /><Empty agent="creatives" title={t("Pick a video ad in the Ad library to copy its shots.")} action={<Primary label={t("Open Ad library")} onClick={() => openArtifact("adlib", { expand: true })} />} /></>;
  const right = at === 0 ? <Primary label={t("Shoot 5 AI shots")} price="$3.60" onClick={go("shooting")} /> : at === 1 ? <Primary label={t("Put it together")} disabled={variant !== "takes" || !take} title={variant === "takes" && take ? undefined : t("Pick a take for shot 3 first")} onClick={go("check")} /> : variant === "approved" ? <Then label={t("Download")} variant="secondary" done={t("In the demo there's no file to save")} /> : <Primary label={t("Approve this ad")} onClick={go("approved")} />;
  return (
    <div className="flex flex-col gap-5">
      <ViewHead title={t("Recreate a video ad · like Ramp's “38 receipts”")} sub={variant === "approved" ? t("Approved · 18 s · 1080×1920") : t("Your AI wrote the storyboard in the reference's rhythm · 5 shots · 18 s")} right={right} />
      <StepLine steps={["Storyboard", "Shots", "Check"]} at={at} />
      <PhoneNote />
      {variant === "reading" && <p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Reading the reference ad's shots…")}</p>}
      {variant === "shot-failed" && <Warn>{t("Shot 4 didn't make (the video model refused the prompt).")} <b className="font-medium">{t("Redo shot 4 · $0.72")}</b></Warn>}
      {variant === "upload-failed" && <Warn>{t("Your clip is over 125 s. Trim it and upload again.")}</Warn>}
      {variant === "approved" && <Done>{t("Approved · in Approved creatives · 18 s · 1080×1920")}</Done>}
      {at === 2 ? (
        <div className="mx-auto grid w-full max-w-[560px] grid-cols-2 gap-6">
          <div className="flex flex-col gap-2"><p className="text-body-2-medium text-text-secondary">{t("Reference")}</p><Frame img="/video/fx/k-behind.jpg" caption={t("38 receipts")} play /></div>
          <div className="flex flex-col gap-2"><p className="text-body-2-medium text-text-secondary">{t("Yours")}</p><Frame img="/video/fx/headline-slam.jpg" caption={t("38 documents")} play /></div>
        </div>
      ) : (
        <div className="grid gap-5 @4xl:grid-cols-[220px_1fr]">
          <div className="flex flex-col gap-2 max-lg:max-w-[180px]"><p className="text-body-2-medium text-text-secondary">{t("Reference · 18 s")}</p><Frame img="/video/fx/k-behind.jpg" caption={t("38 receipts")} play /></div>
          <div className="flex flex-col gap-3">
            {SHOTS.map((s, i) => {
              const shooting = variant === "shooting" && i >= 2;
              const failed = variant === "shot-failed" && i === 3;
              return (
                <div key={tx(s.t)} className="flex gap-3 rounded-2xl bg-background-secondary-default p-3">
                  <div className="w-14 shrink-0">{shooting ? <div className="flex aspect-[9/16] items-center justify-center rounded-xl bg-background-tertiary-default"><RiLoader4Line className="size-5 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-label={t("Shooting")} /></div> : failed ? <div className="flex aspect-[9/16] items-center justify-center rounded-xl bg-background-tertiary-default"><RiErrorWarningLine className="size-5 text-text-secondary" aria-label={t("Didn't make")} /></div> : <Frame img={s.img} small />}</div>
                  <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><span className="tabular-nums">{tx(s.t)}</span>·<span>{s.who}</span><span className="ms-auto">{s.how}{s.how === "AI shot" ? " · $0.72" : ""}</span></p>
                    <p className="text-body-medium text-text-primary">“{s.line}”</p>
                    <p className="text-body-2-regular text-text-secondary">{t("Big words:")} <b className="font-medium">{s.big}</b></p>
                    {variant === "takes" && i === 2 && <div className="flex gap-2 pt-1"><span className="text-body-2-medium text-accent-600">{t("Pick a take for shot 3 (2 takes)")}</span><Primary label={take === 1 ? t("Take 1 picked") : t("Take 1")} variant={take === 1 ? "primary" : "secondary"} onClick={() => setTake(1)} /><Primary label={take === 2 ? t("Take 2 picked") : t("Take 2")} variant={take === 2 ? "primary" : "secondary"} onClick={() => setTake(2)} /></div>}
                    {failed && <div className="pt-1"><Then label={t("Redo shot 4")} price="$0.72" variant="secondary" done={t("Redoing shot 4 · about 2 min")} /></div>}
                  </div>
                </div>
              );
            })}
            <Group title={t("Settings")}>
              <Row label={t("Presenter")} value={t("Maya (made up)")} />
              <Row label={t("Voice-over")} sub={t("ElevenLabs · calm, US")} />
              <Row label={t("Music")} value={t("None")} sub={t("Library sounds only; no music")} />
              <Row label={t("Captions")} value={t("Bold boxed · navy")} />
              <Row label={t("AI shots")} sub={t("Seedance at 480p, final upscaled to 1080×1920 · $0.12 a second")} value={t("3 shots")} />
            </Group>
          </div>
        </div>
      )}
      <Credit />
    </div>
  );
}

// ------------------------------------------------------------------ Video editor
export function VideoEditor({ variant = "storyboard" }: { variant?: string }) {
  const V = useVideo();
  const at = ["look", "empty"].includes(variant) ? 0 : ["clip", "uploading", "landscape", "edited"].includes(variant) ? 1 : ["planning", "hook", "storyboard"].includes(variant) ? 2 : 3;
  const [hook, setHook] = useState<number | null>(variant === "hook" ? null : 0);
  const { openArtifact } = useFrame();
  const go = (v: string) => () => openArtifact(`editor:${v}`, { expand: true });
  const right = at === 2 && variant === "storyboard" ? <Primary label={t("Looks right · next")} onClick={go("edit")} /> : at === 3 && variant !== "making" ? <Primary label={t("Make my video")} price="$0.08" onClick={go("making")} /> : undefined;
  return (
    <div className="flex flex-col gap-5">
      <ViewHead title={t("Short video · Renewals in 42 seconds")} sub={variant === "planning" ? t("Claude is planning your video · about 5 min · you can leave") : t("From your clip · vertical · no music")} right={right} />
      <StepLine steps={["Look", "Your clip", "Storyboard", "Edit and download"]} at={at} />
      <PhoneNote />
      {at === 0 && (
        <>
          {variant === "empty" && <Line className="px-1">{t("Upload a vertical clip (up to about 2 minutes) and I'll edit it like a reel you love.")}</Line>}
          <div className="grid grid-cols-2 gap-3 @3xl:grid-cols-4">{V!.looks.map((l, i) => <button key={l.t} type="button" className={cx("flex flex-col gap-2 rounded-2xl p-2 text-start ring-inset", i === 3 ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}><Frame img={l.img} small /><span className="px-1 text-body-medium text-text-primary">{l.t}</span><span className="px-1 pb-1 text-body-2-regular text-text-tertiary">{l.s}</span></button>)}</div>
        </>
      )}
      {at === 1 && (
        <div className="flex flex-col gap-3">
          {variant === "landscape" && <Warn>{t("This clip is landscape. Vertical works best.")} <b className="font-medium">{t("Use it anyway")}</b> {t("· Upload another")}</Warn>}
          {variant === "edited" && <Warn>{t("This clip looks already edited (cuts and captions found). Upload the raw take for the best result.")}</Warn>}
          <div className="flex flex-col items-center gap-3 rounded-2xl border border-dashed border-border-button-default bg-background-secondary-default px-6 py-10 text-center">
            <RiUpload2Line className="size-6 text-foreground-icon-tertiary" aria-hidden />
            {variant === "uploading" ? <><p className="text-body-medium text-text-primary">{t("Uploading · 48 MB of 120 MB")}</p><span className="block h-1.5 w-60 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full w-2/5 rounded-full bg-accent-500" /></span></> : <><p className="text-body-medium text-text-primary">{t("Drop your clip here")}</p><p className="text-body-2-regular text-text-tertiary">{t("Vertical, up to about 2 minutes · checked for cuts first ($0.001)")}</p><UploadButton label={t("Upload a clip")} accept="video/*" next="editor:uploading" /></>}
          </div>
        </div>
      )}
      {at === 2 && variant === "planning" && <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-5"><p className="flex items-center gap-2 text-body-medium text-text-primary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Claude is planning every moment")}</p><p className="text-body-2-regular text-text-secondary">{t("About 5 minutes on your Claude. I'll post in the chat when the hooks are ready.")}</p></div>}
      {at === 2 && variant !== "planning" && (
        <>
          <section className="flex flex-col gap-2">
            <p className="px-1 text-body-medium text-text-primary">{hook === null ? t("Pick a hook (3 options)") : t("Hook")}</p>
            <div className="grid grid-cols-3 gap-3 @3xl:max-w-[560px]">{["Renewals don't sneak up on you.", "Your calendar is the problem.", "We found $84K in one spreadsheet."].map((h, i) => <button key={h} type="button" onClick={() => setHook(i)} className={cx("flex flex-col gap-2 rounded-2xl p-2 text-start ring-inset", hook === i ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}><Frame img={["/video/fx/headline-slam.jpg", "/video/fx/k-behind.jpg", "/video/fx/count-up.jpg"][i]!} caption={h.split(" ").slice(0, 3).join(" ")} small /><span className="px-1 pb-1 text-body-2-regular text-text-secondary">{h}</span></button>)}</div>
          </section>
          {hook !== null && (
            <section className="flex flex-col gap-2">
              <p className="px-1 text-body-medium text-text-primary">{t("Every moment · 42 s")}</p>
              <div className="grid grid-cols-3 gap-3 @3xl:grid-cols-7">{V!.moments.map((m) => <figure key={m.t} className="flex flex-col gap-1.5"><Frame img={m.img} caption={m.line.split(" ").slice(0, 3).join(" ")} small /><figcaption className="text-caption-1-regular text-text-tertiary"><span className="tabular-nums">{m.t}</span> · {m.fx}</figcaption></figure>)}</div>
            </section>
          )}
        </>
      )}
      {at === 3 && (
        <div className="grid gap-5 @4xl:grid-cols-[200px_1fr_300px]">
          <div className="flex max-h-[520px] flex-col gap-2 overflow-y-auto pe-1">{V!.moments.map((m, i) => <button key={m.t} type="button" className={cx("flex items-center gap-2 rounded-xl p-1.5 text-start", i === 2 ? "bg-accent-500/10" : "hover:bg-background-secondary-default")}><span className="w-10 shrink-0"><Frame img={m.img} small /></span><span className="flex min-w-0 flex-col"><span className="text-caption-1-regular text-text-tertiary tabular-nums">{m.t}</span><span className="truncate text-body-2-medium text-text-primary">{m.line}</span></span></button>)}</div>
          <div className="mx-auto w-full max-w-[280px]">{variant === "making" ? <div className="flex aspect-[9/16] flex-col items-center justify-center gap-2 rounded-xl bg-background-secondary-default text-center"><RiLoader4Line className="size-6 animate-spin motion-reduce:animate-none" aria-hidden /><p className="text-body-medium text-text-primary">{t("Making your video · about 3 min")}</p></div> : variant === "render-failed" ? <div className="flex aspect-[9/16] flex-col items-center justify-center gap-3 rounded-xl bg-background-secondary-default px-4 text-center"><p className="text-body-medium text-text-primary">{t("The video didn't finish.")}</p><Line>{t("Nothing was lost.")}</Line><Primary label={t("Make it again")} price="$0.08" onClick={go("making")} /></div> : <Frame img={V!.moments[2]!.img} caption={t("Here's the 90-day list")} />}</div>
          <div className="flex flex-col gap-3">
            <Group title={t("This moment · 0:09")}>
              <Row label={t("Effect")} value={t("Phone in hand")} />
              <Row label={t("Camera")} value={t("Slow push in")} />
              <Row label={t("Captions")} value={t("Bold boxed · navy")} />
              <Row label={t("Sound effect")} sub={t("From the library · no music")} value={t("Soft click")} />
            </Group>
            <Group title={t("Script")}><Row label={t("Here's the 90-day list we use.")} sub={t("2 cut words · Bring back")} /></Group>
            <input aria-label={t("Or tell Claude")} placeholder={t("Or tell Claude: “bigger captions on 0:15”")} className="h-11 rounded-full bg-background-primary-default px-4 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
          </div>
        </div>
      )}
      <Credit />
    </div>
  );
}

// ------------------------------------------------------------------ Presenter video
export function Presenter({ variant = "script" }: { variant?: string }) {
  const V = useVideo();
  const [p, setP] = useState(variant === "consent" ? 2 : 0);
  const [script, setScript] = useState("Your auditor asks for 38 documents. Most teams spend a quarter finding them. We sent ours one link, because every contract and DPA already lived in Fernway. SOC 2 in a day, not a quarter.");
  const words = script.trim().split(/\s+/).length;
  const { openArtifact } = useFrame();
  const go = (v: string) => () => openArtifact(`presenter:${v}`);
  if (variant === "empty") return <><ViewHead title={t("Presenter video")} /><Empty agent="creatives" title={t("No presenters yet.")} line={t("Make one up from a description, or use your own person with their permission.")} action={<div className="flex flex-wrap justify-center gap-2"><Primary label={t("Make up a presenter")} price="$0.01" onClick={go("script")} /><Primary label={t("Use your own person")} variant="secondary" onClick={go("consent")} /></div>} /></>;
  const ready = variant === "ready" || variant === "word-check" || variant === "approved";
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title="Presenter video · SOC 2 in a day" sub={variant === "approved" ? t("Approved · in Approved creatives") : t("$3.10 · you pay what it costs")} right={ready ? (variant === "approved" ? <Then label={t("Download")} variant="secondary" done={t("In the demo there's no file to save")} /> : <Primary label={t("Approve video")} onClick={go("approved")} />) : variant === "filming" ? undefined : <Primary label={t("Make the video")} price="$3.10" disabled={variant === "consent"} title={variant === "consent" ? t("Say who gave permission to use their face") : undefined} onClick={go("filming")} />} />
      {variant === "filming" && <div className="flex flex-col gap-1.5 rounded-xl bg-background-secondary-default px-3 py-2.5"><p className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Filming · voice done · 3 of 6 pieces · about 6 min left")}</p><span className="block h-1 overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full w-1/2 rounded-full bg-accent-500" /></span></div>}
      {variant === "word-check" && <Warn>{t("Two words came out unclear (“indemnity”). One retake done; still unclear.")} <b className="font-medium">{t("Make it again · $3.10")}</b> {t("· Approve anyway")}</Warn>}
      {ready ? (
        <div className="mx-auto w-full max-w-[260px]"><div className="relative aspect-[9/16] overflow-hidden rounded-xl bg-black">{/* eslint-disable-next-line @next/next/no-img-element */}<img src={V!.presenters[p]!.photo} alt="" className="size-full object-cover" /><span className="absolute inset-x-[8%] bottom-[16%] text-center"><span className="rounded bg-[#1e2a5a] px-2 py-1 text-body-regular font-extrabold text-white uppercase">{t("38 documents")}</span></span><span className="absolute inset-0 m-auto flex size-12 items-center justify-center rounded-full bg-white/85"><RiPlayFill className="size-6 text-black" aria-label={t("Play")} /></span></div></div>
      ) : (
        <>
          <section className="flex flex-col gap-2">
            <p className="px-1 text-body-medium text-text-primary">{t("Presenter")}</p>
            <div className="grid grid-cols-3 gap-3">{V!.presenters.map((x, i) => <button key={x.name} type="button" onClick={() => setP(i)} className={cx("flex flex-col gap-1.5 rounded-2xl p-2 text-start ring-inset", p === i ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}>{/* eslint-disable-next-line @next/next/no-img-element */}<img src={x.photo} alt="" className="aspect-square w-full rounded-xl object-cover" /><span className="px-1 text-body-medium text-text-primary">{x.name}</span><span className="px-1 pb-1 text-caption-1-regular text-text-tertiary">{i === 2 && variant === "consent" ? t("Your own · who gave permission?") : x.sub}</span></button>)}</div>
            {variant === "consent" && <p className="px-1 text-body-2-regular text-text-secondary">{t("Say who gave permission to use their face.")}</p>}
          </section>
          <section className="flex flex-col gap-2">
            <p className="flex items-baseline justify-between px-1 text-body-medium text-text-primary">{t("Script")} <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("{words} words · 6–120 · about {value1} s · $3.10", { words, value1: Math.round(words / 2.5) })}</span></p>
            <textarea aria-label={t("Script")} value={script} onChange={(e) => setScript(e.target.value)} rows={5} className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
          </section>
        </>
      )}
      <Group><Row label={t("Made with")} sub={t("Hailuo for the face · ElevenLabs for the voice")} /></Group>
    </div>
  );
}

// ------------------------------------------------------------------ Video (finished)
export function VideoView() {
  const V = useVideo();
  const [cover, setCover] = useState(0);
  const [used, setUsed] = useState(0);
  const HOOKS = ["Renewals don't sneak up on you.", "Your calendar is the problem."];
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Your video is ready")} sub={t("Renewals in 42 seconds · 42 s · 1080×1920")} right={<Then label={t("Download")} variant="primary" done={t("In the demo there's no file to save")} />} />
      <div className="mx-auto w-full max-w-[260px]"><Frame img={V!.moments[cover * 2]!.img} caption={t("Renewals don't sneak up")} play /></div>
      <Group title={t("Cover")}>
        <div className="flex gap-2 py-3 pe-3">{[0, 1, 2].map((i) => <button key={i} type="button" onClick={() => setCover(i)} className={cx("w-14 overflow-hidden rounded-lg ring-inset", cover === i ? "ring-2 ring-accent-500" : "ring-1 ring-separator-border")}><Frame img={V!.moments[i * 2]!.img} small /></button>)}</div>
      </Group>
      <Group title={t("Hook versions")}>{HOOKS.map((h, i) => <Row key={h} label={h} value={used === i ? <Status size="sm">{t("Used")}</Status> : <Quiet onClick={() => setUsed(i)}>{t("Use this")}</Quiet>} />)}</Group>
      <Group title={t("Post text")}><Row label="LinkedIn" sub={t("Most missed renewals are a calendar problem. Here's the 90-day list we use →")} value={<CopyText text="Most missed renewals are a calendar problem. Here's the 90-day list we use →" />} /><Row label={t("Instagram")} sub={t("Renewals, sorted in 42 seconds. #legalops")} value={<CopyText text="Renewals, sorted in 42 seconds. #legalops" />} /></Group>
      <div className="flex gap-2 px-1"><Then label={t("Send to my phone")} variant="secondary" done={t("Sent to your phone")} /></div>
      <Credit />
    </div>
  );
}

// ------------------------------------------------------------------ Webinar clips
export function Webinar({ variant = "candidates" }: { variant?: string }) {
  const V = useVideo();
  return V ? <WebinarBody variant={variant} CLIPS={V.clips} /> : null;
}
function WebinarBody({ variant, CLIPS }: { variant: string; CLIPS: CrVideoView["summary"]["clips"] }) {
  const [keep, setKeep] = useState(CLIPS.map((c) => c.keep));
  const [asked, setAsked] = useState(false);
  const [trimmed, setTrimmed] = useState<number[]>([]);
  const { openArtifact } = useFrame();
  if (variant === "locked") return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Webinar clips")} />
      <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
        <RiLockLine className="size-6 text-foreground-icon-tertiary" aria-hidden />
        <p className="text-headline-medium text-text-primary">{"Webinar clips isn't on for Fernway."}</p>
        <Line>{t("Upload a webinar and get 4–8 short clips with captions.")}</Line>
        {asked ? <Done>{t("Requested · we'll email you")}</Done> : <Primary label={t("Request access")} onClick={() => setAsked(true)} />}
      </div>
    </div>
  );
  if (variant === "empty") return <><ViewHead title={t("Webinar clips")} /><Empty agent="creatives" title={t("Upload a webinar recording")} line={t("MP4, up to 2 hours. Speech to text is $0.22 an hour.")} action={<UploadButton label={t("Upload a recording")} accept="video/mp4,video/*" next="webinar:running" />} /></>;
  if (variant === "running") return <><ViewHead title={t("Webinar clips · Renewals without surprises")} /><p className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary"><RiLoader4Line className="size-4 animate-spin motion-reduce:animate-none" aria-hidden />{t("Finding the best moments · about 8 min for a 1-hour webinar")}</p></>;
  if (variant === "failed") return <><ViewHead title={t("Webinar clips")} /><Warn>{t("We couldn't find speech in this file. Is the sound on?")}</Warn></>;
  const n = keep.filter(Boolean).length;
  return (
    <div className="flex flex-col gap-4">
      <ViewHead title={t("Webinar clips · Renewals without surprises")} sub={variant === "done" ? t("4 clips made · in Approved creatives") : t("48 min · 12 candidate clips · keep the ones you like")} right={variant === "done" ? <Then label={t("Download all")} variant="secondary" done={t("In the demo there's no file to save")} /> : <Primary label={t("Make {n} clips", { n })} price="$0.08" disabled={!n} title={n ? undefined : t("Keep at least one clip")} onClick={() => openArtifact("webinar:done")} />} />
      <div className="grid grid-cols-2 gap-3 @2xl:grid-cols-3">
        {CLIPS.map((c, i) => (
          <figure key={c.t} className={cx("flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-2", !keep[i] && "opacity-55")}>
            <Frame img={c.img} caption={c.t.split(" ").slice(0, 3).join(" ")} small play />
            <figcaption className="flex flex-col gap-1 px-1"><span className="text-body-2-medium text-text-primary">{c.t}</span><span className="text-caption-1-regular text-text-tertiary tabular-nums">{c.at} · {c.len}</span>
              <span className="flex items-center justify-between">{trimmed.includes(i) ? <Done onUndo={() => setTrimmed(trimmed.filter((x) => x !== i))}>{t("Trimmed to the sentence")}</Done> : <Quiet onClick={() => setTrimmed([...trimmed, i])} title={t("Cut the dead air at the start and end")}><RiScissorsLine className="size-4" aria-hidden />{t("Trim")}</Quiet>}<Toggle label={t("Keep {t}", { t: c.t })} on={keep[i]!} onChange={(v) => setKeep(keep.map((x, j) => (j === i ? v : x)))} /></span>
            </figcaption>
          </figure>
        ))}
      </div>
      <Group><Row label={t("Pace")} value={t("Snappy")} /><Row label={t("Caption style")} value={t("Bold boxed · navy")} /></Group>
      <Credit />
    </div>
  );
}

export function Pills({ children }: { children: ReactNode }) { return <span className="flex flex-wrap gap-1.5">{children}</span>; }
export { RiCheckLine, RiDownloadLine };
