"use client";
import { fitPicture } from "@/lib/fit-picture";
import { t, tx } from "@/lib/i18n";

// Presenter video on a real company's own presenters, in the new look. Who presents comes from /api/ads/presenter: made
// up (a photo of a person who doesn't exist, made on the customer's own fal or Higgsfield key) or the customer's own
// person (a photo and who gave permission); the video itself is a
// /api/video job of kind "presenter": the customer's own Claude Code or Codex makes it on this computer, the filming
// is billed by their own fal or Higgsfield account. This panel picks who, takes the script, and reviews the videos.
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { RiAddLine, RiUserVoiceLine } from "@remixicon/react";
import { useState } from "react";
import { Status } from "@/components/agent-ui/kit";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea } from "@/components/agent-search/ui";
import { fileSrc } from "@/lib/ad-library";
import { createVideo, deleteVideo, usePresenters, useVideo, videoAct, videoRunning, type Video, type VideoPay } from "@/lib/creatives-live";
import { Group, PanelTitle, Primary } from "../../linkedin/_shared/panels";
import { Done, Line, Warn } from "../../linkedin/_shared/cards";
import { AiGate, PayLine, Player, Progress, useVideoBrand, videoStatus } from "./live-video";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
/** A second of filming, at the high end of the listed price (Seedance 2.5, 480p). */
const TAKE_USD_PER_SECOND = 0.1;
const usdPrice = (n: number) => `$${n.toFixed(2)}`;
const words = (t: string) => t.split(/\s+/).filter(Boolean).length;

export function LivePresenter({ script: first }: { /** Filled in from a chat. */ script?: string } = {}) {
  const { d, err, setErr, load } = usePresenters(); const brand = useVideoBrand();
  const [picked, setPick] = useState<string | null>(null); const pick = picked ?? d?.presenters[0]?.id ?? null; const [script, setScript] = useState(first ?? "");
  const [busy, setBusy] = useState(false); const [adding, setAdding] = useState(false);
  const n = words(script); const secs = Math.round(n / 2.6);
  if (!d) return <div className="flex flex-col gap-3"><PanelTitle title={t("Presenter video")} />{err ? <LoadFailed what={t("presenters")} onRetry={() => { setErr(""); void load(); }} /> : <Skeleton rows={3} />}</div>;
  const why = !d.ai.ready ? t("Connect Claude Code or Codex first") : !d.pay ? t("Add your fal or Higgsfield key first") : !pick ? t("Pick who presents") : n < 1 ? t("Write what they say") : undefined;
  // Filmed about 28 words at a time (the video model's limit is 30 seconds a take) and joined into one video.
  const takes = Math.max(1, Math.ceil(n / 28)); const cost = usdPrice((secs + takes) * TAKE_USD_PER_SECOND);
  const make = async () => {
    setBusy(true); setErr("");
    try { await createVideo({ kind: "presenter", name: t("Presenter video"), script: script.trim(), presenter: pick, shape: "9:16", captions: true, brand }); setScript(""); await load(); }
    catch (e) { setErr((e as Error).message); }
    setBusy(false);
  };
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Presenter video")} sub={t("A script, spoken by a presenter · 9:16 · captions in your brand color")}
        right={<Primary busy={!!busy} label={busy ? t("Starting…") : t("Make the video")} disabled={busy || !!why} title={(why ? (why ? (why ? (why ? tx(why) : why) : why) : why) : why)} onClick={() => void make()} />} />
      {err && <Warn>{tx(err)}</Warn>}
      {!d.ai.ready && <AiGate />}
      {d.ai.ready && <PayLine pay={d.pay} to={t("film the presenter")} />}
      <Group title={t("Who presents")} action={d.presenters.length > 0 && !adding ? <Primary label={t("New presenter")} variant="ghost" onClick={() => setAdding(true)} /> : undefined}>
        {d.presenters.length === 0 ? <div className="flex flex-col items-start gap-2 p-1 pb-3"><Line>{t("Make up a person who doesn't exist, or add your own with their permission.")}</Line>{!adding && <Primary label={t("Add a presenter")} variant="secondary" onClick={() => setAdding(true)} />}</div>
          : <div className="grid grid-cols-3 gap-2 p-1 pe-3 pb-3 lg:grid-cols-5">{d.presenters.map((p) => (
            <button key={p.id} type="button" aria-pressed={pick === p.id} onClick={() => setPick(p.id)} className={cx("flex min-w-0 cursor-pointer flex-col gap-1 rounded-xl p-1.5 text-start ring-1", pick === p.id ? "bg-accent-500/6 ring-2 ring-accent-500" : "bg-background-primary-default ring-separator-border")}>
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={fileSrc(p.still_key)} alt="" className="aspect-[2/3] w-full rounded-lg object-cover" />
              <span className="truncate px-0.5 text-body-2-medium text-text-primary" title={p.persona ?? undefined}>{p.name}</span>
              <span className="px-0.5 text-caption-1-regular text-text-tertiary">{p.source === "made" ? t("Made up") : t("Your own, with permission")}</span>
            </button>))}
            <button type="button" title={t("New presenter")} onClick={() => setAdding(true)} className="flex min-h-32 cursor-pointer flex-col items-center justify-center gap-1 rounded-xl border border-dashed border-separator-border text-text-secondary hover:bg-background-secondary-default"><RiAddLine className="size-5" aria-hidden /><span className="text-body-2-medium">{t("New")}</span></button>
          </div>}
      </Group>
      {adding && <AddPresenter pay={d.pay} onClose={() => setAdding(false)} onAdded={(id) => { setAdding(false); setPick(id); void load(); }} />}
      <Group title={t("What they say")}>
        <div className="flex flex-col gap-1.5 p-1 pe-3 pb-3">
          <AutoTextarea aria-label={t("Script")} value={script} onChange={(e) => setScript(e.target.value)} placeholder={t("Short sentences, one idea, like a person talks")} className={cx(input, "min-h-32 resize-none")} />
          <p className="px-1 text-body-2-regular text-text-tertiary tabular-nums">{n === 0 ? t("Any length · a long script is filmed in takes and joined") : <>{t("{n} words · about {secs} s", { n, secs })}{takes > 1 ? ` · ${t("filmed in {takes} takes and joined", { takes })}` : ""}{d.pay ? ` · ${t("up to about {cost} on your account", { cost })}` : ""}</>}</p>
        </div>
      </Group>
      {d.videos.length > 0 && <Group title={t("Your videos · {value1}", { value1: d.videos.length })}>
        <div className="grid grid-cols-2 gap-3 p-1 pe-3 pb-3 lg:grid-cols-4">{d.videos.map((v) => <VideoCard key={v.id} first={v} onGone={() => void load()} />)}</div>
      </Group>}
    </div>
  );
}

/** One presenter video: its progress while it's made, then the player to approve or download; a failed one tries again. */
function VideoCard({ first, onGone }: { first: Video; onGone: () => void }) {
  // The card follows its own video (every 3 s while it's being made); the list's copy shows until the first answer.
  const one = useVideo(first.id); const v = one.v ?? first; const c = v.clips[0];
  const [busy, setBusy] = useState("");
  const act = async (key: string, body: object) => { setBusy(key); one.setErr(""); try { one.setV(await videoAct(v.id, body)); } catch (e) { one.setErr((e as Error).message); } setBusy(""); };
  const remove = async () => { setBusy("delete"); try { await deleteVideo(v.id); onGone(); } catch (e) { one.setErr((e as Error).message); setBusy(""); } };
  const save = () => { if (!c) return; const a = document.createElement("a"); a.href = `${c.video}${c.video.includes("?") ? "&" : "?"}download=1`; a.download = "presenter-video.mp4"; document.body.appendChild(a); a.click(); a.remove(); };
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      {c && (v.stage === "review" || v.stage === "approved") ? <Player clip={c} shape={v.choices.shape} fill />
        : <span className="flex aspect-[9/16] flex-col justify-center overflow-hidden rounded-xl bg-background-primary-default p-2 ring-1 ring-separator-border">
          {videoRunning(v) ? <Progress v={v} /> : <span className="text-center text-caption-1-regular text-text-tertiary">{v.stage === "failed" ? (tx(v.error ?? t("It didn't finish"))) : videoStatus(v)}</span>}
        </span>}
      {v.choices.script && <span className="line-clamp-2 text-caption-1-regular text-text-secondary" title={v.choices.script}>“{v.choices.script}”</span>}
      {c?.note && (v.stage === "review" || v.stage === "approved") && <Warn>{c.note}</Warn>}
      {one.err && <Warn>{one.err}</Warn>}
      <span className="flex flex-wrap items-center gap-1">
        {v.stage === "failed" ? <><Primary busy={busy === "retry"} label={busy === "retry" ? t("Starting…") : t("Try again")} variant="secondary" disabled={!!busy} onClick={() => void act("retry", { action: "retry" })} /><ConfirmButton label={t("Delete video")} question={t("Delete it for good?")} yes={t("Delete")} disabled={!!busy} onConfirm={() => void remove()} /></>
          : c && v.stage === "approved" ? <><Done onUndo={() => void act("undo", { action: "unapprove_clip", n: c.n })}>{t("Approved")}</Done><Primary label={t("Download video")} variant="ghost" onClick={save} /></>
          : c && v.stage === "review" ? <><Primary busy={busy === "ok"} label={busy === "ok" ? t("Approving…") : t("Approve video")} variant="secondary" disabled={!!busy} onClick={() => void act("ok", { action: "approve_clip", n: c.n })} /><Primary label={t("Download video")} variant="ghost" onClick={save} /></>
          : <Status size="sm">{videoStatus(v)}</Status>}
      </span>
    </div>
  );
}

/** A new presenter: made up (a photo made on the customer's own fal or Higgsfield key), or their own person with permission. */
function AddPresenter({ pay, onClose, onAdded }: { pay: VideoPay; onClose: () => void; onAdded: (id: string) => void }) {
  const [mode, setMode] = useState<"made" | "own">("made");
  const [persona, setPersona] = useState(""); const [setting, setSetting] = useState(""); const [name, setName] = useState("");
  const [file, setFile] = useState<File | null>(null); const [consent, setConsent] = useState("");
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const why = mode === "made" ? (!pay ? t("Add your fal or Higgsfield key first") : persona.trim().length < 8 ? t("Say who they are (age, role)") : undefined)
    : !file ? t("Choose their photo") : consent.trim().length < 10 ? t("Say who gave permission, and when") : undefined;
  const save = async () => {
    setBusy(true); setErr("");
    let r: Response | null;
    if (mode === "made") r = await fetch("/api/ads/presenter", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "presenter", persona, setting, name }) }).catch(() => null);
    else { const f = new FormData(); f.set("photo", await fitPicture(file!, 8_000_000, 3_000)); f.set("name", name); f.set("consent", consent); r = await fetch("/api/ads/presenter", { method: "POST", body: f }).catch(() => null); }
    const j = (r ? await r.json().catch(() => ({})) : {}) as { id?: string; error?: string };
    if (!r?.ok || !j.id) { setErr(tx(j.error ?? t("That didn't work · try again"))); setBusy(false); return; }
    onAdded(j.id);
  };
  const tab = (k: "made" | "own", l: string) => <button type="button" aria-pressed={mode === k} onClick={() => { setMode(k); setErr(""); }} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border", mode === k ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>{tx(l)}</button>;
  const label = mode === "made" ? (busy ? t("Making the photo…") : t("Make the presenter")) : busy ? t("Saving…") : t("Add presenter");
  return (
    <Group title={t("New presenter")} action={<span className="flex gap-1"><Primary busy={!!busy} label={tx(label)} variant="secondary" disabled={busy || !!why} title={(why ? (why ? (why ? (why ? tx(why) : why) : why) : why) : why)} onClick={() => void save()} /><Primary label={t("Cancel")} variant="ghost" disabled={busy} onClick={onClose} /></span>}>
      <div className="flex flex-col gap-2 p-1 pe-3 pb-3">
        <div className="flex gap-1">{tab("made", t("Make one up"))}{tab("own", t("Your own person"))}</div>
        {mode === "made" ? <>
          <p className="text-body-2-regular text-text-tertiary" title={t("Never describe a real or famous person")}>{t("A real-looking phone photo of a person who doesn't exist.")}</p>
          <input aria-label={t("Who they are")} value={persona} onChange={(e) => setPersona(e.target.value)} placeholder={t("Who they are (age, role)")} className={input} />
          <input aria-label={t("Where they are")} value={setting} onChange={(e) => setSetting(e.target.value)} placeholder={t("Where they are (optional)")} className={input} />
          <input aria-label={t("Name")} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Name, for you (optional)")} className={input} />
          <PayLine pay={pay} to={t("make the photo")} />
        </> : <>
          <p className="text-body-2-regular text-text-tertiary">{t("Someone who agreed to appear: facing the camera, head and shoulders.")}</p>
          <label className="flex items-center gap-2 text-body-2-regular text-text-secondary"><RiUserVoiceLine className="size-4" aria-hidden /><input type="file" aria-label={t("Photo")} accept="image/jpeg,image/png,image/webp" onChange={(e) => setFile(e.target.files?.[0] ?? null)} /></label>
          <input aria-label={t("Name")} value={name} onChange={(e) => setName(e.target.value)} placeholder={t("Their name")} className={input} />
          <input aria-label={t("Who gave permission")} title={t("Only someone who agreed to appear")} value={consent} onChange={(e) => setConsent(e.target.value)} placeholder={t("Who gave permission, and when")} className={input} />
        </>}
        {err && <Warn>{tx(err)}</Warn>}
      </div>
    </Group>
  );
}
