"use client";
import { msg, t, tn, tx } from "@/lib/i18n";

// Creatives on a real company's own work, in the new look. Same routes and store as the old screens:
// Make an ad = app/creatives/ads/page.tsx (POST /api/ads/make, a durable job; versions land in the company's made ads),
// the made creative's page = app/creatives/library/[id] (approve, download, edit words, upload paused to Meta through
// /api/ads/engine → ad_writes), Approved = app/creatives/library (made ads + ads made from the website), saved styles =
// the LinkedIn pictures' styles, who pays = components/own-keys.tsx (/api/ads/keys). The demo never reaches
// these: live-resolve.tsx answers only for a signed-in company.
import { their } from "@/lib/possessive";
import { RiImageLine, RiLoader4Line } from "@remixicon/react";
import { useEffect, useRef, useState } from "react";
import { useFrame } from "@/components/agent-ui/kit";
import { ConfirmButton } from "@/components/agent-ui/kit/a11y";
import { Named } from "@/components/agent-ui/kit/logo";
import { cx } from "@/components/agent-ui/utils/cx";
import { walletOn } from "@/lib/mode";
import { AutoTextarea } from "@/components/agent-search/ui";
import { useCredits } from "@/lib/credits-store";
import { MADE_RATIO, madeChannel, madeSizeName } from "@/lib/made-ad";
import { cents } from "@/lib/money";
import { followMakeJob, type MakeVersion } from "@/lib/creatives-live";
import { atLabel, gtm, gtmNow, useGtm, type MadeAd, type SizeId } from "@/lib/gtm";
import type { MakerFill } from "@/contracts/frame";
import { fileSrc, useAdLibrary } from "@/lib/ad-library";
import { PROVIDER_NAME, refundPay, useGenKeys, type GenProvider, type Pay, type PayResult } from "@/lib/ad-pay";
import { brandLookId } from "@/lib/ig-looks";
import { fileUrl } from "@/lib/ig-make";
import { Group, PanelTitle, Primary, Row } from "../../linkedin/_shared/panels";
import { Done, Line, Warn } from "../../linkedin/_shared/cards";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";

const input = "w-full rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-accent-500";
const tile = "flex min-w-0 cursor-pointer flex-col gap-2 rounded-2xl bg-background-primary-default p-2 text-start shadow-xs ring-1 ring-separator-border hover:shadow-md";
const Img = ({ src, className, alt = "" }: { src: string; className?: string; alt?: string }) => (
  // eslint-disable-next-line @next/next/no-img-element
  <img src={src} alt={alt} loading="lazy" className={className} />
);
const Grey = ({ children }: { children: React.ReactNode }) => <p className="px-1 text-body-2-regular text-text-tertiary">{children}</p>;

/** A made picture or clip, fitted to its size. */
function MadeArt({ m, play }: { m: Pick<MadeAd, "key" | "video" | "size" | "headline">; play?: boolean }) {
  return (
    <span className="flex w-full items-center justify-center overflow-hidden rounded-xl bg-background-secondary-default" style={{ aspectRatio: String(MADE_RATIO[m.size] ?? 1) }}>
      {m.video ? <video src={fileSrc(m.video)} poster={fileSrc(m.key)} muted loop playsInline controls={play} className="size-full object-contain"
        onMouseEnter={(e) => { if (!play) void e.currentTarget.play(); }} onMouseLeave={(e) => { if (!play) e.currentTarget.pause(); }} />
        : <Img src={fileSrc(m.key)} alt={m.headline} className="size-full object-contain" />}
    </span>
  );
}
const download = (href: string, name: string) => { const a = document.createElement("a"); a.href = href; a.download = name; document.body.appendChild(a); a.click(); a.remove(); };
const fileName = (m: MadeAd) => `${(m.headline || "ad").replace(/\W+/g, "-").slice(0, 40)}-${m.size}.${m.video ? "mp4" : "jpg"}`;

/* ================================================================ Make: the ways to start, then drafts */

const STARTS: { id: string; label: string; line: string; open: string; expand?: boolean }[] = [ // data-ok: the product's ways to start
  { id: "words", label: msg("Ad"), line: msg("A picture or a 6-second video from your words"), open: "make:words" },
  { id: "site", label: msg("Ad from your website"), line: msg("What buyers say and competitors run, then ideas to pick"), open: "make:site", expand: true },
  { id: "like", label: msg("Like an ad you like"), line: msg("Pick one in the ad library: its layout and feel, your words"), open: "adlib", expand: true },
  { id: "set", label: msg("Every size"), line: msg("One message in LinkedIn, Meta and Google sizes"), open: "make:set", expand: true },
  { id: "carousel", label: msg("Carousel"), line: msg("8–12 slides in your main style"), open: "picture-new::carousel" },
  { id: "infographic", label: msg("Infographic"), line: msg("One 4:5 picture in your main style"), open: "picture-new" },
  { id: "presenter", label: msg("Presenter video"), line: msg("A script, spoken by a presenter"), open: "presenter" },
  { id: "short", label: msg("Short video"), line: msg("An ad with motion, a demo, an explainer, or your own recording"), open: "make:video" },
  { id: "webinar", label: msg("Webinar clips"), line: msg("The best clips from a long recording"), open: "webinar" },
  { id: "recreate", label: msg("Recreate a video ad"), line: msg("Your version of an ad that works"), open: "recreate" },
];

export function LiveMake() {
  const g = useGtm(); const { openArtifact } = useFrame();
  const drafts = (g.creatives.made ?? []).filter((m) => m.state === "draft");
  const approved = (g.creatives.made ?? []).filter((m) => m.state === "approved").length;
  const pics = (g.social.infographics ?? []).filter((x) => x.v2).length;
  const [gone, setGone] = useState<MadeAd[] | null>(null);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Make ads")} sub={(() => { const made = [approved ? t("{approved} approved", { approved }) : "", pics ? tn(pics, "{count} picture or carousel", "{count} pictures and carousels") : ""].filter(Boolean).join(" · "); return made ? `${made}${g.creatives.brand ? t(", on your brand") : ""}` : undefined; })()} />
      <div className="grid grid-cols-2 gap-2 lg:grid-cols-3">
        {STARTS.map((s) => (
          <button key={s.id} type="button" onClick={() => openArtifact(s.open, s.expand ? { expand: true } : undefined)} className={cx(tile, "p-3")}>
            <span className="text-body-medium text-text-primary">{tx(s.label)}</span>
            <span className="text-body-2-regular text-text-tertiary">{s.line}</span>
          </button>
        ))}
      </div>
      {gone && <Done>{gone.length === 1 ? t("Draft discarded") : t("{length} drafts discarded", { length: gone.length })} · <button type="button" className="cursor-pointer underline" onClick={() => { gtm.restoreMade(gone); setGone(null); }}>{t("Undo")}</button></Done>}
      {drafts.length > 0 && <Group title={t("Drafts · {length}", { length: drafts.length })} action={<Primary label={t("Approve all {length}", { length: drafts.length })} variant="secondary" onClick={() => gtm.setMadeState(drafts.map((m) => m.id), "approved")} />}>
        <div className="grid grid-cols-2 gap-3 p-1 lg:grid-cols-4">
          {drafts.slice(0, 24).map((m) => (
            <div key={m.id} className="flex min-w-0 flex-col gap-1.5">
              <button type="button" onClick={() => openArtifact(`variants:${m.id}`)} className="cursor-pointer" title={m.brief}><MadeArt m={m} /></button>
              <span className="truncate px-0.5 text-body-2-medium text-text-primary">{m.headline || t("No words")}</span>
              <span className="flex flex-wrap gap-1"><Primary label={t("Approve")} variant="secondary" onClick={() => gtm.setMadeState([m.id], "approved")} /><Primary label={t("Discard")} variant="ghost" onClick={() => { gtm.removeMade([m.id]); setGone([m]); }} /></span>
            </div>
          ))}
        </div>
      </Group>}
    </div>
  );
}

/* ================================================================ Make an ad from your words (or like a library ad) */

type Kind = "image" | "video";
type AdSize = "li-1x1" | "li-4x5" | "li-1.91" | "meta-9x16";
const SIZES: { id: AdSize; label: string; hint: string }[] = [ // data-ok: the product's sizes
  { id: "li-1x1", label: msg("Square"), hint: msg("1:1 · LinkedIn feed, desktop and mobile") },
  { id: "li-4x5", label: msg("Feed post, tall"), hint: msg("4:5 · takes more of the mobile feed") },
  { id: "li-1.91", label: msg("Feed post, wide"), hint: msg("1.91:1 · LinkedIn's landscape") },
  { id: "meta-9x16", label: msg("Story"), hint: msg("9:16 · stories and reels") },
];
type Version = MakeVersion;
/** What the picture is asked to be, from a chat's brief: the kind of picture first, then the chat's words. */
const fillBrief = (f?: MakerFill) => !f ? "" : [f.maker === "cartoon" ? "A single cartoon panel." : f.maker === "slide" ? "One carousel slide." : f.maker === "social" ? "A social media image." : f.maker === "explainer" ? "An illustrated explainer scene." : "", f.about].filter(Boolean).join(" ");
type Run = { job: string; kind: Kind; size: AdSize; headline: string; brief: string; refId?: string; refCompany?: string; versions: Version[]; state: "making" | "ready" | "failed"; paid?: PayResult };
/** The run in flight, kept while the panel is closed so reopening carries on watching it (the job itself is durable). */
let current: Run | null = null;

export function LiveAdMaker({ refId, from, fill }: { refId?: string; from?: string; /** Filled in from a chat. */ fill?: MakerFill }) {
  const g = useGtm(); const { openArtifact } = useFrame(); const { lib } = useAdLibrary(); const me = useCredits();
  const ref = refId ? lib?.ads.find((a) => a.id === refId) : undefined;
  const src = from ? (g.creatives.made ?? []).find((m) => m.id === from) : undefined;
  const [kind, setKind] = useState<Kind>(src?.kind ?? fill?.kind ?? "image"); const [size, setSize] = useState<AdSize>((SIZES.find((s) => s.id === (src?.size ?? fill?.size))?.id) ?? "li-1x1"); const [n, setN] = useState(fill?.versions ? Math.max(1, fill.versions) : 2);
  const [brief, setBrief] = useState(src?.brief ?? fillBrief(fill)); const [headline, setHeadline] = useState(src?.headline ?? fill?.headline ?? ""); const [cta, setCta] = useState(fill?.button ?? ""); const [motion, setMotion] = useState(fill?.motion ?? "");
  // A run from before belongs to another ad: a chat's brief starts clean.
  const [run, setRunState] = useState<Run | null>(fill ? null : current); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const setRun = (r: Run | null) => { current = r; setRunState(r); };
  const stopFollow = useRef<(() => void) | null>(null);
  const { status: keys } = useGenKeys(); const [payPick, setPayPick] = useState<Pay | null>(null);
  const own = Object.keys(keys?.keys ?? {}) as GenProvider[]; const pick: Pay = payPick && (payPick === "credits" || own.includes(payPick)) ? payPick : keys?.pay ?? "credits";
  const pay: Pay = !walletOn() && pick === "credits" && own.length ? own[0]! : pick;
  useEffect(() => { if (ref?.format === "Video") setKind("video"); }, [ref?.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const b = g.creatives.brand;
  const each = me?.numbers ? me.prices?.[kind === "video" ? "creatives.ad_video" : "creatives.ad_image"] : undefined;

  const poll = (r: Run) => {
    stopFollow.current?.();
    stopFollow.current = followMakeJob(r.job, r.kind === "video", (j) => {
      if (!j) { setRun({ ...r, state: "failed" }); return; }
      const next: Run = { ...r, versions: j.versions, state: j.state };
      setRun(next);
      if (j.state === "making") return;
      const ok = j.versions.filter((v) => v.state === "ready" && v.key);
      if (!ok.length) { void refundPay(r.paid); return; }
      const have = new Set((gtmNow().creatives.made ?? []).map((m) => m.id));
      gtm.addMade(ok.map((v, i) => ({ id: `${r.job}-${i}`, kind: r.kind, headline: r.headline || r.brief.slice(0, 60), brief: r.brief, size: r.size as SizeId, key: v.key!, video: v.video, refId: r.refId, refCompany: r.refCompany, state: "draft" as const, at: new Date().toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) })).filter((m) => !have.has(m.id)));
    });
  };
  // Reopened while a run was being made: keep watching it.
  useEffect(() => { if (current?.state === "making") poll(current); return () => { stopFollow.current?.(); }; }, []); // eslint-disable-line react-hooks/exhaustive-deps

  const make = async () => {
    if (!brief.trim()) { setErr(t("Say what the ad is about")); return; }
    setErr(""); setBusy(true);
    // The server holds each version's cost from the wallet and settles it at the real cost (pipeline/ads/make.ts).
    const r = await fetch("/api/ads/make", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
      kind, size, versions: n, brief, headline, cta, motion, refKey: ref?.pic ?? undefined, pay,
      brand: b ? { name: b.logoText, colors: b.colors, fonts: b.fonts, tone: b.tone } : undefined,
    }) }).then(async (x) => ({ ok: x.ok, j: await x.json().catch(() => ({})) })).catch(() => ({ ok: false, j: {} as Record<string, string> }));
    setBusy(false);
    if (!r.ok) { setErr((r.j.error ? (r.j.error ? (r.j.error ? (r.j.error ? tx(r.j.error) : r.j.error) : r.j.error) : r.j.error) : r.j.error) || t("Couldn't start. Try again.")); return; }
    const next: Run = { job: r.j.job, kind, size, headline, brief, refId: ref?.id, refCompany: ref?.company, versions: Array.from({ length: n }, () => ({ state: "making" as const })), state: "making", paid: { ok: true, pay } };
    setRun(next); poll(next);
  };
  const seg = (keys: [string, string][], value: string, on: (v: string) => void) => (
    <div className="flex flex-wrap gap-1">{keys.map(([k, l]) => <button key={k} type="button" aria-pressed={value === k} onClick={() => on(k)} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset", value === k ? "bg-background-tertiary-default text-text-primary ring-separator-border" : "text-text-secondary ring-separator-border hover:bg-background-secondary-default")}>{tx(l)}</button>)}</div>
  );
  const what = kind === "video" ? (n === 1 ? "video" : "videos") : (n === 1 ? "picture" : "pictures");
  const making = busy || run?.state === "making";
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Make an ad")} sub={t("Your words, drawn exactly, on your brand")}
        right={<span className="flex flex-col items-end gap-1"><Primary busy={!!busy} label={busy ? t("Starting…") : t("Make {n} {what}", { n, what })} disabled={making || !brief.trim()} title={brief.trim() ? undefined : t("Say what it's about")} onClick={() => void make()} />
          <span className="text-caption-1-regular text-text-tertiary">{pay === "credits" ? (each !== undefined ? t("{value1} each", { value1: cents(each) }) : walletOn() ? t("From your wallet") : t("Billed to your own account")) : t("Billed by {value1}", { value1: PROVIDER_NAME[pay] })}{walletOn() && own.length > 0 && <> · <button type="button" className="cursor-pointer underline" title={t("Pay this run another way")} onClick={() => setPayPick(pay === "credits" ? own[0]! : "credits")}>{pay === "credits" ? t("Use my {value1}", { value1: PROVIDER_NAME[own[0]!] }) : t("Use the wallet")}</button></>}</span></span>} />
      {seg([["image", t("Picture")], ["video", t("Video")]], kind, (v) => setKind(v as Kind))}
      <Group title={t("Like this")}>
        {ref ? <div className="flex items-center gap-3 p-1">
          {ref.pic && <Img src={fileSrc(ref.pic)} className="size-16 rounded-lg object-cover" />}
          <div className="flex min-w-0 flex-1 flex-col"><span className="text-body-2-medium text-text-primary">{ref.company}</span><span className="line-clamp-2 text-caption-1-regular text-text-tertiary" title={t("Its layout and feel only: never its words, logo or colors")}>{ref.headline || ref.copy || t("{format} ad", { format: ref.format })}</span></div>
          <Primary label={t("Remove")} variant="ghost" onClick={() => openArtifact("make:words")} />
        </div> : <Row label={t("No reference")} sub={t("Its layout and feel only, never its words")} value={<Primary label={t("Pick from the ad library")} variant="ghost" onClick={() => openArtifact("adlib", { expand: true })} />} />}
      </Group>
      <div className="flex flex-col gap-2 px-1">
        <AutoTextarea aria-label={t("What it's about")} value={brief} onChange={(e) => { setBrief(e.target.value); setErr(""); }} placeholder={t("What it's about")} className={cx(input, "min-h-20 resize-none")} />
        <input aria-label={t("Headline on the ad")} title={t("Drawn on the ad exactly as you type it")} maxLength={500} value={headline} onChange={(e) => setHeadline(e.target.value)} placeholder={t("Headline on the ad (empty for no words)")} className={input} />
        <input aria-label={t("Button")} maxLength={200} value={cta} onChange={(e) => setCta(e.target.value)} placeholder={t("Button text")} className={input} />
        {kind === "video" && <input aria-label={t("What moves")} title={t("Empty: a slow push-in with the words kept still")} maxLength={2000} value={motion} onChange={(e) => setMotion(e.target.value)} placeholder={t("What moves (optional)")} className={input} />}
        <div className="flex flex-wrap items-center gap-3">
          <label className="flex items-center gap-2 text-body-2-regular text-text-secondary">{t("Size")}<select aria-label={t("Size")} value={size} onChange={(e) => setSize(e.target.value as AdSize)} title={tx(SIZES.find((s) => s.id === size)?.hint ?? "")} className={cx(input, "w-auto py-1.5")}>{SIZES.map((s) => <option key={s.id} value={s.id}>{tx(s.label)}</option>)}</select></label>
          <label className="flex items-center gap-2 text-body-2-regular text-text-secondary">{t("Versions")}<select aria-label={t("Versions")} value={n} onChange={(e) => setN(+e.target.value)} className={cx(input, "w-auto py-1.5")}>{[...new Set([1, 2, 3, 4, 6, 8, 10, 12, n])].sort((a, b) => a - b).map((k) => <option key={k} value={k}>{k}</option>)}</select></label>
        </div>
        {!b?.confirmed && <Grey>{t("Uses your brand ·")} <button type="button" className="cursor-pointer underline" onClick={() => openArtifact("company:brand")}>{t("Check it first")}</button></Grey>}
        {err && <Warn>{tx(err)}</Warn>}
      </div>
      {run && <Group title={run.state === "making" ? (run.kind === "video" ? t("Making the pictures, then the clips · about 2 min") : t("Making · about 30 s")) : t("Versions")}>
        <div className="grid grid-cols-2 gap-3 p-1">{run.versions.map((v, i) => {
          const m = (g.creatives.made ?? []).find((x) => x.id === `${run.job}-${i}`);
          return (
            <div key={i} className="flex min-w-0 flex-col gap-1.5">
              {v.key ? <button type="button" className="cursor-pointer" onClick={() => m && openArtifact(`variants:${m.id}`)}><MadeArt m={{ key: v.key, video: v.video, size: run.size as SizeId, headline: run.headline }} /></button>
                : <span className="flex aspect-square items-center justify-center rounded-xl bg-background-secondary-default text-body-2-regular text-text-tertiary">{v.state === "failed" ? (tx(v.error ?? t("Failed"))) : <RiLoader4Line className="size-5 animate-spin motion-reduce:animate-none" aria-hidden />}</span>}
              {v.state === "animating" && <Grey>{t("Making the clip…")}</Grey>}
              {m && (m.state === "approved" ? <Primary label={t("Approved ✓")} variant="ghost" title={t("Back to draft")} onClick={() => gtm.setMadeState([m.id], "draft")} /> : <Primary label={t("Approve")} variant="secondary" onClick={() => gtm.setMadeState([m.id], "approved")} />)}
            </div>);
        })}</div>
      </Group>}
    </div>
  );
}

/* ================================================================ One made creative */

const CTAS = ["LEARN_MORE", "SIGN_UP", "BOOK_NOW", "GET_QUOTE", "CONTACT_US", "DOWNLOAD", "SUBSCRIBE", "APPLY_NOW", "REQUEST_TIME"];
type MetaView = { meta?: { connected?: boolean; status?: string }; adSets?: { id: string; name: string; campaign?: string }[] };

/** Upload to Meta, paused: the same queue and checks as the old page (pipeline/meta/publish.ts askUpload → ad_writes). */
function MetaSend({ body, text: first }: { body: Record<string, string>; text: string }) {
  const { openArtifact } = useFrame();
  const [meta, setMeta] = useState<MetaView | null>(null); const [failed, setFailed] = useState(false); const [adSet, setAdSet] = useState(""); const [cta, setCta] = useState("LEARN_MORE");
  const [text, setText] = useState(first); const [link, setLink] = useState(""); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null);
  const load = () => { setFailed(false); void fetch("/api/ads/engine?view=meta", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((b: MetaView) => { setMeta(b); if (b.adSets?.[0]) setAdSet(b.adSets[0].id); }).catch(() => setFailed(true)); };
  useEffect(load, []); // eslint-disable-line react-hooks/exhaustive-deps
  if (!meta) return failed ? <LoadFailed what="Meta" onRetry={load} /> : <Skeleton rows={1} />;
  const ok = meta.meta?.connected && meta.meta.status === "ok";
  const send = async () => {
    setBusy(true); setMsg(null);
    const r = await fetch("/api/ads/engine", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "upload", ...body, adSetId: adSet, headline: body.headline || text.slice(0, 80), primaryText: text, link, cta }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setMsg(r?.ok ? { text: t("Queued · it uploads paused within a minute") } : { bad: true, text: j.error ?? t("Couldn't send it · try again") }); setBusy(false);
  };
  return (
    <Group title={t("Send to Meta, paused")}>
      {!ok ? <Row label={t("Meta isn't connected")} value={<Primary label={t("Connect Meta")} variant="ghost" onClick={() => openArtifact("connections")} />} /> : <div className="flex flex-col gap-2 p-1">
        <div className="flex flex-wrap gap-2">
          <select aria-label={t("Ad set")} value={adSet} onChange={(e) => setAdSet(e.target.value)} className={cx(input, "w-auto py-1.5")}>{(meta.adSets ?? []).map((s) => <option key={s.id} value={s.id}>{s.name}{s.campaign ? ` · ${s.campaign}` : ""}</option>)}</select>
          <select aria-label={t("Button")} value={cta} onChange={(e) => setCta(e.target.value)} className={cx(input, "w-auto py-1.5")}>{CTAS.map((x) => <option key={x} value={x}>{x.replace(/_/g, " ").toLowerCase().replace(/^./, (k) => k.toUpperCase())}</option>)}</select>
        </div>
        <input aria-label={t("Primary text")} value={text} onChange={(e) => setText(e.target.value)} placeholder={t("Primary text")} className={input} />
        <input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Landing page")} value={link} onChange={(e) => setLink(e.target.value)} placeholder="https://… landing page" className={input} />
        <div><Primary busy={!!busy} label={busy ? t("Sending…") : t("Upload paused")} disabled={busy || !adSet || !text.trim() || !/^https:\/\//.test(link)} title={t("Nothing spends until you turn it on in Meta")} onClick={() => void send()} /></div>
        {msg && (msg.bad ? <Warn>{msg.text}</Warn> : <Done>{msg.text}</Done>)}
      </div>}
    </Group>
  );
}

export function LiveMade({ id }: { id: string }) {
  const g = useGtm(); const { openArtifact } = useFrame();
  const all = g.creatives.made ?? []; const m = all.find((x) => x.id === id);
  if (!m) return <div className="flex flex-col gap-3"><PanelTitle title={t("Creative")} /><Line>{t("It was discarded.")}</Line><div><Primary label={t("Open Make")} variant="secondary" onClick={() => openArtifact("make")} /></div></div>;
  const sizes = m.campaignId ? all.filter((x) => x.campaignId === m.campaignId && x.variant === m.variant) : [m];
  const set = m.campaignId ? g.creatives.campaigns.find((c) => c.id === m.campaignId) : undefined;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={m.headline || t("Ad")} sub={[m.state === "approved" ? t("Approved") : t("Draft"), m.kind === "video" ? t("Video · 6 s") : madeSizeName(m.size), madeChannel(m.size), set ? t("Set: {value1}", { value1: set.title }) : "", m.refCompany ? t("like {value1} ad", { value1: their(m.refCompany) }) : "", atLabel(m.at)].filter(Boolean).join(" · ")}
        right={<span className="flex flex-wrap gap-2">
          {m.state === "approved" ? <Primary label={t("Unapprove")} variant="secondary" onClick={() => gtm.setMadeState([m.id], "draft")} /> : <Primary label={t("Approve")} onClick={() => gtm.setMadeState([m.id], "approved")} />}
          <ConfirmButton label={t("Discard creative")} question={t("Discard it?")} yes={t("Discard")} onConfirm={() => { gtm.removeMade([m.id]); openArtifact("make"); }} />
        </span>} />
      {sizes.length > 1 && <div className="flex flex-wrap gap-1 px-1">{sizes.map((x) => <button key={x.id} type="button" aria-pressed={x.id === m.id} onClick={() => openArtifact(`variants:${x.id}`)} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border", x.id === m.id ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>{madeChannel(x.size)} {madeSizeName(x.size)}</button>)}</div>}
      <div className="mx-auto w-full" style={{ maxWidth: (MADE_RATIO[m.size] ?? 1) >= 1 ? 560 : 380 }}><MadeArt m={m} play /></div>
      {m.brief && <Grey>{m.brief}</Grey>}
      <Group>
        <Row label={m.video ? t("Download the video") : t("Download the picture")} value={<Primary label={t("Download")} variant="ghost" onClick={() => download(fileSrc(m.video ?? m.key), fileName(m))} />} />
        {sizes.length > 1 && <Row label={t("Every size of this version · {length}", { length: sizes.length })} value={<Primary label={t("Download all {length}", { length: sizes.length })} variant="ghost" onClick={() => sizes.forEach((x, i) => setTimeout(() => download(fileSrc(x.video ?? x.key), fileName(x)), i * 400))} />} />}
        <Row label={t("Change the words")} sub={t("Make it again with your changes")} value={<Primary label={t("Edit words")} variant="ghost" onClick={() => openArtifact(`make:edit:${m.id}`)} />} />
      </Group>
      {m.state === "approved" && m.kind === "image" && <MetaSend body={{ imageKey: m.key, headline: m.headline }} text={m.headline} />}
    </div>
  );
}

/* ================================================================ Approved */

type EngineCreative = { id: string; size: string; view: string | null; placements?: unknown[] };
const ENGINE_LABEL: Record<string, string> = { "meta-4x5": msg("Meta · feed, tall"), "meta-9x16": msg("Meta · story"), "meta-1x1": msg("Meta · square"), "li-1x1": msg("LinkedIn · square"), "li-4x5": msg("LinkedIn · feed, tall"), "li-1.91": msg("LinkedIn · feed, wide") };
const ENGINE_RATIO: Record<string, string> = { "meta-4x5": "4/5", "meta-9x16": "9/16", "meta-1x1": "1/1", "li-1x1": "1/1", "li-4x5": "4/5", "li-1.91": "1.91/1" };

export function LiveApproved() {
  const g = useGtm(); const { openArtifact } = useFrame();
  const made = (g.creatives.made ?? []).filter((m) => m.state === "approved");
  const [engine, setEngine] = useState<EngineCreative[] | null>(null); const [failed, setFailed] = useState(false);
  const load = () => { setFailed(false); void fetch("/api/ads/engine?view=creatives&status=approved", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject())).then((j) => setEngine(j.creatives ?? [])).catch(() => setFailed(true)); };
  useEffect(load, []); // eslint-disable-line react-hooks/exhaustive-deps
  const [kind, setKind] = useState<"all" | "image" | "video">("all"); const [ch, setCh] = useState("all");
  const videos = made.filter((m) => m.kind === "video").length; const eng = engine ?? []; const total = made.length + eng.length;
  const channels = ["LinkedIn", t("Meta ads"), t("Google ads")].map((c) => ({ c, n: made.filter((m) => madeChannel(m.size) === c).length + (kind === "video" ? 0 : eng.filter((e) => (c === "Meta ads" ? e.size.startsWith("meta") : c === "LinkedIn" ? e.size.startsWith("li") : false)).length) }));
  const shown = made.filter((m) => (kind === "all" || m.kind === kind) && (ch === "all" || madeChannel(m.size) === ch));
  const engShown = kind === "video" ? [] : eng.filter((e) => ch === "all" || (ch === "Meta ads" ? e.size.startsWith("meta") : ch === "LinkedIn" ? e.size.startsWith("li") : false));
  const pill = (on: boolean, label: string, click: () => void, off?: boolean) => <button type="button" aria-pressed={on} disabled={off} onClick={click} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border disabled:cursor-default disabled:opacity-50", on ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>{tx(label)}</button>;
  if (failed) return <div className="flex flex-col gap-4"><PanelTitle title={t("Approved creatives")} /><LoadFailed what={t("approved creatives")} onRetry={load} /></div>;
  if (!engine && !made.length) return <div className="flex flex-col gap-4"><PanelTitle title={t("Approved creatives")} /><Skeleton rows={4} /></div>;
  if (engine && total === 0) return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Approved creatives")} right={<Primary label={t("Make an ad")} onClick={() => openArtifact("make")} />} />
      <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
        <RiImageLine className="size-6 text-foreground-icon-tertiary" aria-hidden />
        <p className="text-body-medium text-text-primary">{t("Nothing approved yet")}</p>
        <Line>{t("Approve an ad and it lands here, with where it runs.")}</Line>
      </div>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Approved creatives")} sub={total ? [t("{approved} approved", { approved: total }), total - videos ? tn(total - videos, "{count} picture", "{count} pictures") : "", videos ? tn(videos, "{count} video", "{count} videos") : ""].filter(Boolean).join(" · ") : undefined}
        right={shown.length > 0 ? <Primary label={t("Download {length}", { length: shown.length })} variant="secondary" onClick={() => shown.forEach((m, i) => setTimeout(() => download(fileSrc(m.video ?? m.key), fileName(m)), i * 400))} /> : undefined} />
      <div className="flex flex-wrap gap-1 px-1">
        {pill(kind === "all", t("All {total}", { total }), () => setKind("all"))}{pill(kind === "image", t("Pictures {value1}", { value1: total - videos }), () => setKind("image"), total - videos === 0)}{pill(kind === "video", t("Videos {videos}", { videos }), () => setKind("video"), !videos)}
        <span className="mx-1 w-px bg-separator-border" />
        {pill(ch === "all", t("Everywhere"), () => setCh("all"))}{channels.map((x) => <span key={x.c}>{pill(ch === x.c, `${x.c} ${x.n}`, () => setCh(x.c), !x.n)}</span>)}
      </div>
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {shown.map((m) => { const set = m.campaignId ? g.creatives.campaigns.find((c) => c.id === m.campaignId) : undefined; return (
          <button key={m.id} type="button" onClick={() => openArtifact(`variants:${m.id}`)} className={tile} title={m.brief}>
            <MadeArt m={m} />
            <span className="truncate px-1 text-body-2-medium text-text-primary">{m.headline || t("No words")}</span>
            <span className="truncate px-1 text-caption-1-regular text-text-tertiary">{m.kind === "video" ? t("Video") : madeSizeName(m.size)} · {madeChannel(m.size)}{set ? ` · ${set.title}` : ""}</span>
          </button>); })}
        {engShown.map((e) => (
          <a key={e.id} href={e.view ?? undefined} target="_blank" rel="noreferrer" className={tile} title={t("Made from your website · opens the picture")}>
            <span className="block w-full overflow-hidden rounded-xl bg-background-secondary-default" style={{ aspectRatio: ENGINE_RATIO[e.size] ?? "1/1" }}>{e.view && <Img src={e.view} className="size-full object-cover" />}</span>
            <span className="truncate px-1 text-caption-1-regular text-text-tertiary">{t("{value1} · from your website{value2}", { value1: ENGINE_LABEL[e.size] ?? e.size, value2: e.placements?.length ? t(" · on Meta") : "" })}</span>
          </a>
        ))}
      </div>
      {engShown.length > 0 && <Grey>{t("Ads made from your website keep their recipe and Meta upload in")} <button type="button" className="cursor-pointer underline" onClick={() => openArtifact("make:site", { expand: true })}>{t("Ad from your website")}</button>.</Grey>}
    </div>
  );
}

/* ================================================================ Our styles (the saved styles every picture uses) */

export function LiveStyles() {
  const g = useGtm(); const { openArtifact } = useFrame();
  const looks = g.social.igLooks ?? []; const main = looks[0]?.id;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Our styles")} sub={looks.length ? t("{length} saved · the main style is picked on every new picture", { length: looks.length }) : undefined} right={<Primary label={t("New style")} variant={looks.length ? "secondary" : "primary"} onClick={() => openArtifact("picture-look")} />} />
      {looks.length === 0 ? <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
        <RiImageLine className="size-6 text-foreground-icon-tertiary" aria-hidden />
        <p className="text-body-medium text-text-primary">{t("No saved style yet")}</p>
        <Line>{t("Make a picture and Save as our style, or start from a picture you like.")}</Line>
        <Primary label={t("Make a picture")} variant="secondary" onClick={() => openArtifact("picture-new")} />
      </div> : <div className="grid grid-cols-2 gap-3 lg:grid-cols-3">
        {looks.map((l) => (
          <div key={l.id} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-primary-default p-2 shadow-xs ring-1 ring-separator-border">
            <Img src={fileUrl(l.exampleKey)} className="aspect-[4/5] w-full rounded-xl object-cover" />
            <span className="truncate px-1 text-body-2-medium text-text-primary">{l.name}</span>
            <span className="px-1 text-caption-1-regular text-text-tertiary">{l.id === main ? t("Main style") : t("Saved style")} · {l.kind === "carousel" ? t("Carousels") : t("Pictures")}</span>
            <span className="flex flex-wrap gap-1 px-0.5">
              <Primary label={t("Use")} variant="secondary" title={t("Make a picture in this style")} onClick={() => openArtifact(`picture-new::${l.kind === "carousel" ? "carousel" : ""}:${brandLookId(l.id)}`)} />
              {l.id !== main && <Primary label={t("Make main")} variant="ghost" onClick={() => gtm.makeMainLook(l.id)} />}
              <ConfirmButton label={t("Remove style")} question={t("Remove “{name}”?", { name: l.name })} onConfirm={() => gtm.removeBrandLook(l.id)} />
            </span>
          </div>
        ))}
      </div>}
    </div>
  );
}

/* ================================================================ Who pays: the wallet or the company's own fal / Higgsfield key */

const HELP: Record<GenProvider, { line: string; models: string; where: string; domain: string; ph: string }> = {
  fal: { line: msg("Pictures, ad videos and AI presenters · billed by fal"), models: msg("GPT Image 2.5 and Hailuo video"), where: "https://fal.ai/dashboard/keys", domain: "fal.ai", ph: msg("fal API key") },
  higgsfield: { line: msg("Pictures, ad videos and AI presenters · billed by Higgsfield"), models: msg("Grok Image and Hailuo video"), where: "https://console.higgsfield.ai", domain: "higgsfield.ai", ph: msg("Key ID:secret") },
};

export function LivePays({ bare }: { bare?: boolean } = {}) {
  const { status, connect, remove, setDefault } = useGenKeys(); const { openSettings } = useFrame();
  const [open, setOpen] = useState<GenProvider | null>(null); const [key, setKey] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const save = async (p: GenProvider) => { setBusy(true); setErr(""); try { await connect(p, key.trim()); setKey(""); setOpen(null); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  const ownKeys = Object.keys(status?.keys ?? {}) as GenProvider[];
  const pays: Pay[] = walletOn() ? ["credits", ...ownKeys] : ownKeys;
  const cur = status && !walletOn() && status.pay === "credits" && ownKeys.length ? ownKeys[0] : status?.pay;
  return (
    <div className="flex flex-col gap-4">
      {!bare && <PanelTitle title={t("Who pays")} sub={walletOn() ? t("Pictures and video: your wallet at cost, or your own key") : t("Pictures and video: billed to your own account, at cost")} />}
      {/* What makes them, which one to take and what it costs, before asking for a key. */}
      {bare && <div className="flex flex-col gap-1 rounded-2xl bg-background-primary-default p-4 ring-1 ring-border-button-default">
        <span className="text-body-medium text-text-primary">{t("What makes your pictures and videos?")}</span>
        <span className="text-body-2-regular text-text-secondary">{status?.dataKey ? t("Your agents make ads, carousels and videos with treg, on the key you already added. There's nothing else to connect.") : t("Your agents make ads, carousels and videos with treg, on the same key as your data. Add it once and both work.")}</span>
        <span className="text-body-2-regular text-text-secondary">{t("You see the price and approve before anything is made.")}</span>
      </div>}
      {pays.length > 1 && <Group title={t("Pay with")}>
        <div className="flex flex-wrap gap-1 p-1">{pays.map((p) => <button key={p} type="button" aria-pressed={cur === p} onClick={() => void setDefault(p).catch(() => {})} className={cx("min-h-9 cursor-pointer rounded-full px-3 text-body-2-medium ring-1 ring-inset ring-separator-border", cur === p ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary")}>{p === "credits" ? t("Wallet") : t("My {value1} account", { value1: PROVIDER_NAME[p] })}</button>)}</div>
        <Grey>{t("You can still switch each time you make something.")}</Grey>
      </Group>}
      <Group title={bare ? t("Start here") : undefined}>
        <Row label={<Named name="treg" domain="treg.to" size={24} />} sub={!status?.dataKey ? t("Pictures and ad videos · same key as your data") : ownKeys.length ? t("Used when you pick it on a card") : t("Makes your pictures and ad videos")}
          value={!status ? undefined : status.dataKey ? <span className="text-body-2-medium text-text-secondary">{t("On")}</span> : <Primary label={t("Add key")} onClick={() => openSettings("providers")} />} />
      </Group>
      <Group title={bare ? t("Or use one you already have") : undefined}>
        {(["fal", "higgsfield"] as GenProvider[]).map((p) => { const k = status?.keys[p]; return (
          <div key={p} className="flex flex-col gap-2 py-1">
            <Row label={<Named name={PROVIDER_NAME[p]} domain={HELP[p].domain} size={24} />} sub={k ? t("Key …{last4} · checked {value1}", { last4: k.last4, value1: new Date(k.at).toLocaleDateString("en-US", { day: "numeric", month: "short" }) }) : `${HELP[p].line} · ${HELP[p].models}`}
              value={k ? <ConfirmButton label={t("Remove key")} question={t("Remove the key?")} onConfirm={() => void remove(p).catch(() => {})} /> : open !== p ? <Primary label={t("Add key")} variant="ghost" onClick={() => { setOpen(p); setKey(""); setErr(""); }} /> : undefined} />
            {open === p && !k && <div className="flex flex-col gap-2 px-1 pb-2">
              <input type="password" autoComplete="off" autoFocus aria-label={t("{value1} key", { value1: PROVIDER_NAME[p] })} placeholder={HELP[p].ph} value={key} onChange={(e) => { setKey(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && key.trim() && void save(p)} className={input} />
              {err && <Warn>{tx(err)}</Warn>}
              <div className="flex flex-wrap items-center gap-2"><Primary busy={!!busy} label={busy ? t("Checking…") : t("Check and save key")} disabled={busy || key.trim().length < 16} title={t("Checked free")} onClick={() => void save(p)} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setOpen(null)} /><Primary label={t("Get a key")} variant="ghost" href={HELP[p].where} /></div>
            </div>}
          </div>); })}
      </Group>
      <SpeechKeys />
    </div>
  );
}

/* The company's own speech key (ElevenLabs or OpenAI): videos hear a recording's words on it instead of on this computer.
   Kept sealed on the server (/api/video/keys); only the last 4 characters come back. ElevenLabs also voices presenters. */
type Hear = "elevenlabs" | "openai";
const HEAR: Record<Hear, { name: string; line: string; where: string; domain: string; ph: string }> = {
  elevenlabs: { name: "ElevenLabs", line: msg("Scribe · billed by ElevenLabs · also voices presenters"), where: "https://elevenlabs.io/app/settings/api-keys", domain: "elevenlabs.io", ph: msg("ElevenLabs API key") },
  openai: { name: "OpenAI", line: msg("Whisper · billed by OpenAI"), where: "https://platform.openai.com/api-keys", domain: "openai.com", ph: msg("OpenAI API key") },
};
function SpeechKeys() {
  const [keys, setKeys] = useState<Partial<Record<Hear, { last4: string } | null>> | null>(null); const [failed, setFailed] = useState(false);
  const [open, setOpen] = useState<Hear | null>(null); const [key, setKey] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const call = async (method: string, body?: object, qs = "") => {
    const r = await fetch(`/api/video/keys${qs}`, { method, headers: body ? { "content-type": "application/json" } : undefined, body: body ? JSON.stringify(body) : undefined });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(j.error || t("Something went wrong · try again"));
    setKeys(j.keys ?? {});
  };
  const load = () => { setFailed(false); void call("GET").catch(() => setFailed(true)); };
  useEffect(load, []); // eslint-disable-line react-hooks/exhaustive-deps
  const save = async (p: Hear) => { setBusy(true); setErr(""); try { await call("POST", { provider: p, key: key.trim() }); setKey(""); setOpen(null); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  return (
    <Group title={t("Words in your recordings")}>
      {failed ? <LoadFailed what={t("your speech keys")} onRetry={load} /> : !keys ? <Skeleton rows={2} /> : (["elevenlabs", "openai"] as Hear[]).map((p) => { const k = keys?.[p]; return (
        <div key={p} className="flex flex-col gap-2 py-1">
          <Row label={<Named name={HEAR[p].name} domain={HEAR[p].domain} size={24} />} sub={k ? t("Key …{last4}", { last4: k.last4 }) : HEAR[p].line}
            value={k ? <ConfirmButton label={t("Remove key")} question={t("Remove the key?")} onConfirm={() => void call("DELETE", undefined, t("?provider={p}", { p })).catch(() => {})} /> : open !== p ? <Primary label={t("Add key")} variant="ghost" onClick={() => { setOpen(p); setKey(""); setErr(""); }} /> : undefined} />
          {open === p && !k && <div className="flex flex-col gap-2 px-1 pb-2">
            <input type="password" autoComplete="off" autoFocus aria-label={t("{value1} key", { value1: HEAR[p].name })} placeholder={HEAR[p].ph} value={key} onChange={(e) => { setKey(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && key.trim() && void save(p)} className={input} />
            {err && <Warn>{tx(err)}</Warn>}
            <div className="flex flex-wrap items-center gap-2"><Primary busy={!!busy} label={busy ? t("Checking…") : t("Check and save key")} disabled={busy || key.trim().length < 16} title={t("Checked free")} onClick={() => void save(p)} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setOpen(null)} /><Primary label={t("Get a key")} variant="ghost" href={HEAR[p].where} /></div>
          </div>}
        </div>); })}
      <Grey>{t("Without a key, your videos are heard on this computer, free.")}</Grey>
    </Group>
  );
}

/** A LinkedIn post (a carousel's "Post on LinkedIn"): it lives in LinkedIn, so this opens it there. */
export function OpenInLinkedIn({ id }: { id: string }) {
  useEffect(() => { window.location.assign(`/agent/linkedin?open=${encodeURIComponent(`post:${id}`)}`); }, [id]);
  return <Grey>{t("Opening the post in LinkedIn…")}</Grey>;
}
