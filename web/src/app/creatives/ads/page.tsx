"use client";
import { whenVisible } from "@/lib/poll";
// Make an ad. Left: what to make (picture or video, a reference from the Ad library, what it's about, the words,
// size, versions). Right: the versions as they arrive; approve one and it goes to Approved creatives. The words are the
// customer's, drawn exactly; we never write them.
import { Suspense, useEffect, useRef, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { AgentPage, UndoBar } from "@/components/gtm-ui";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import { Empty, ErrorLine, PageHeader, Section } from "@/components/ui";
import { useCredits } from "@/components/credits";
import { PROVIDER_NAME, refundPay, useGenKeys, type GenProvider, type Pay, type PayResult } from "@/lib/ad-pay";
import { gtm, useGtm, type MadeAd, type SizeId } from "@/lib/gtm";
import { act } from "@/lib/store";
import { fileSrc, useAdLibrary } from "@/lib/ad-library";
import { RecreateStart } from "@/components/ad-recreate";
import { AdStart } from "@/components/ad-engine";
import { cents } from "@/lib/money";
import { walletOn } from "@/lib/mode";

export default function MakeAdPage() { return <AgentPage><Suspense><Body /></Suspense></AgentPage>; }

type Kind = "image" | "video";
type AdSize = "li-1x1" | "li-4x5" | "li-1.91";
// Sizes in plain words ("Feed post, tall", never pixel sizes or model names); the ratio is on hover.
const SIZES: { id: AdSize; label: string; hint: string; ratio: number }[] = [
  { id: "li-1x1", label: "Square", hint: "1:1 · LinkedIn feed, desktop and mobile", ratio: 1 },
  { id: "li-4x5", label: "Feed post, tall", hint: "4:5 · takes more of the mobile feed", ratio: 0.8 },
  { id: "li-1.91", label: "Feed post, wide", hint: "1.91:1 · LinkedIn's landscape", ratio: 1.91 },
];
type Version = { state: "making" | "animating" | "ready" | "failed"; key?: string; video?: string; error?: string };
type Run = { job: string; kind: Kind; size: AdSize; headline: string; brief: string; refId?: string; refCompany?: string; versions: Version[]; state: "making" | "ready" | "failed"; paid?: PayResult; live: boolean };

function Body() {
  const g = useGtm(); const router = useRouter(); const q = useSearchParams(); const { lib } = useAdLibrary(); const me = useCredits();
  const ref = lib?.ads.find((a) => a.id === q.get("ref"));
  // ?h= &b= &size= come from a creative page's "Edit words": the same ad, ready to make again with changes.
  const [kind, setKind] = useState<Kind>("image"); const [size, setSize] = useState<AdSize>(SIZES.find((s) => s.id === q.get("size"))?.id ?? "li-1x1"); const [n, setN] = useState(2);
  const [brief, setBrief] = useState(q.get("b") ?? ""); const [headline, setHeadline] = useState(q.get("h") ?? ""); const [cta, setCta] = useState(""); const [motion, setMotion] = useState("");
  const [run, setRun] = useState<Run | null>(null); const [gone, setGone] = useState<MadeAd[] | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  // Who pays this run: the default from Settings until changed here.
  const { status: keys } = useGenKeys(); const [payPick, setPayPick] = useState<Pay | null>(null);
  const own = Object.keys(keys?.keys ?? {}) as GenProvider[]; const pick: Pay = payPick && (payPick === "credits" || own.includes(payPick)) ? payPick : keys?.pay ?? "credits";
  const pay: Pay = !walletOn() && pick === "credits" && own.length ? own[0]! : pick;
  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); }, []);
  useEffect(() => { if (ref?.format === "Video") setKind("video"); }, [ref?.id]);  // eslint-disable-line react-hooks/exhaustive-deps

  const b = g.creatives.brand; const action = kind === "video" ? "creatives.ad_video" : "creatives.ad_image";
  const each = me?.numbers ? me.prices?.[action] : undefined;
  const made = (g.creatives.made ?? []).filter((m) => m.state === "draft" && !(run && m.id.startsWith(`${run.job}-`)));

  const poll = (r: Run) => {
    timer.current = setTimeout(() => whenVisible(async () => {
      const j = await fetch(`/api/ads/make?job=${r.job}`).then((x) => x.json()).catch(() => null);
      if (!j || j.error) { setRun({ ...r, state: "failed" }); return; }
      const next: Run = { ...r, versions: j.versions, state: j.state };
      setRun(next);
      if (j.state === "making") { poll(next); return; }
      const ok = (j.versions as Version[]).filter((v) => v.state === "ready" && v.key);
      if (!ok.length) { void refundPay(r.paid); return; }
      gtm.addMade(ok.map((v, i) => ({ id: `${r.job}-${i}`, kind: r.kind, headline: r.headline || r.brief.slice(0, 60), brief: r.brief, size: r.size as SizeId, key: v.key!, video: v.video, refId: r.refId, refCompany: r.refCompany, state: "draft", at: new Date().toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }) } satisfies MadeAd)));
    }), r.kind === "video" ? 6000 : 3000);
  };

  const make = async () => {
    if (!brief.trim()) { setErr("Say what the ad is about"); return; }
    setErr(""); setBusy(true);
    // The server holds each version's cost from the wallet and settles it at the real cost (pipeline/ads/make.ts);
    // charging here as well took the money twice.
    const c: PayResult = { ok: true, pay };
    const r = await fetch("/api/ads/make", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
      kind, size, versions: n, brief, headline, cta, motion, refKey: ref?.pic ?? undefined, pay,
      brand: b ? { name: b.logoText, colors: b.colors, fonts: b.fonts, tone: b.tone } : undefined,
    }) }).then(async (x) => ({ ok: x.ok, j: await x.json().catch(() => ({})) })).catch(() => ({ ok: false, j: {} as Record<string, string> }));
    setBusy(false);
    if (!r.ok) { void refundPay(c); setErr(r.j.error || "Couldn't start. Try again."); return; }
    const next: Run = { job: r.j.job, kind, size, headline, brief, refId: ref?.id, refCompany: ref?.company, versions: Array.from({ length: n }, () => ({ state: "making" })), state: "making", paid: c, live: r.j.live };
    setRun(next); poll(next);
  };

  // The third choice, Recreate a video ad: its own form; the recreation then opens on its own page.
  const recreate = q.get("mode") === "recreate";
  // Start from a website: the default. Your own words (today's form) when asked, or when a link brings a
  // reference ad (Ad library, ABM).
  const fromSite = !recreate && q.get("mode") !== "words" && !ref;
  const modeHref = (m: string) => `/creatives/ads?${new URLSearchParams({ mode: m || "words", ...(ref ? { ref: ref.id } : {}) })}`;
  const modes = (
    <div className="chips rcmodes" role="group" aria-label="What to make">
      <button className={!recreate && kind === "image" ? "on" : ""} onClick={() => { setKind("image"); if (recreate) router.replace(modeHref("")); }}><Icon name="image" size={13} />Picture</button>
      <button className={!recreate && kind === "video" ? "on" : ""} onClick={() => { setKind("video"); if (recreate) router.replace(modeHref("")); }} title="A 6-second clip made from the picture"><Icon name="video" size={13} />Video</button>
      <button className={recreate ? "on" : ""} onClick={() => router.replace(modeHref("recreate"))} title="A video ad you like, shot by shot: same shots and rhythm, your product and words"><Icon name="wand" size={13} />Recreate a video ad</button>
    </div>
  );
  if (fromSite) return (
    <>
      <PageHeader title="Make an ad" sub="From your website: what buyers say, what competitors run, then ideas for you to pick" back={["/creatives/make", "Make"]} actions={<Link className="btn" href="/creatives/ad-library"><Icon name="grid" size={14} />Ad library</Link>} />
      <AdStart wordsHref="/creatives/ads?mode=words" />
    </>
  );
  if (recreate) return (
    <>
      <PageHeader title="Make an ad" sub="Same shots and rhythm as an ad you like, your product and words" back={["/creatives/make", "Make"]} actions={<Link className="btn" href="/creatives/ad-library"><Icon name="grid" size={14} />Ad library</Link>} />
      <div style={{ marginBottom: 14 }}>{modes}</div>
      <RecreateStart ad={ref} />
    </>
  );

  const ratio = SIZES.find((s) => s.id === (run?.size ?? size))!.ratio;
  return (
    <>
      <PageHeader title="Make an ad" sub="A picture or a short video for LinkedIn, on your brand" back={["/creatives/make", "Make"]} actions={<Link className="btn" href="/creatives/ad-library"><Icon name="grid" size={14} />Ad library</Link>} />
      {/* The three tabs sit above both columns on every tab. */}
      <div style={{ marginBottom: 14 }}>{modes}</div>
      <div className="mkad">
        <div className="card mkform">

          <div className="mkfield"><span className="tiny dim">Like this</span>
            {ref ? <div className="mkref">
                {ref.pic && /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(ref.pic)} alt="" />}
                <div className="col grow" style={{ gap: 2, minWidth: 0 }}><span className="row small" style={{ gap: 6 }}><Favicon domain={ref.domain} size={14} /><b>{ref.company}</b></span>
                  <span className="tiny dim mkclamp">{ref.headline || ref.copy || `${ref.format} ad`}</span>
                  <span className="tiny dim" title="Its layout and feel only: never its words, logo or colors">Layout and feel only</span></div>
                <button className="btn ghost small" onClick={() => router.replace("/creatives/ads")} aria-label="Remove the reference"><Icon name="x" size={13} /></button>
              </div>
              : <Link className="btn small" href="/creatives/ad-library" style={{ alignSelf: "flex-start" }}><Icon name="grid" size={13} />Pick from the Ad library</Link>}
          </div>

          <label className="mkfield"><span className="tiny dim">What it&apos;s about</span>
            <textarea className="input" rows={3} placeholder="Write what it's about" value={brief} onChange={(e) => { setBrief(e.target.value); setErr(""); }} aria-invalid={!!err && !brief.trim()} /></label>
          <label className="mkfield"><span className="tiny dim" title="Drawn on the ad exactly as you type it">Headline on the ad</span>
            <input className="input" maxLength={90} placeholder="Leave empty for no words" value={headline} onChange={(e) => setHeadline(e.target.value)} /></label>
          <label className="mkfield"><span className="tiny dim">Button</span>
            <input className="input" maxLength={30} placeholder="Button text" value={cta} onChange={(e) => setCta(e.target.value)} /></label>
          {kind === "video" && <label className="mkfield"><span className="tiny dim" title="Leave empty for a slow push-in with the words kept still">What moves (optional)</span>
            <input className="input" maxLength={300} placeholder="E.g. the laptop screen lights up, then the camera pushes in" value={motion} onChange={(e) => setMotion(e.target.value)} /></label>}

          <div className="mkrow2">
            <label className="mkfield"><span className="tiny dim">Size</span>
              <select className="input" aria-label="Size" value={size} onChange={(e) => setSize(e.target.value as AdSize)} title={SIZES.find((s) => s.id === size)?.hint}>{SIZES.map((s) => <option key={s.id} value={s.id}>{s.label}</option>)}</select></label>
            <label className="mkfield"><span className="tiny dim">Versions</span>
              <select className="input" aria-label="Versions" value={n} onChange={(e) => setN(+e.target.value)}>{[1, 2, 3, 4].map((k) => <option key={k} value={k}>{k}</option>)}</select></label>
          </div>
          {!b?.confirmed && <span className="tiny dim">Uses your brand · <Link href="/company/brand">Check it first</Link></span>}

          {err && <ErrorLine>{err}</ErrorLine>}
          {/* The Make button is pinned to the bottom of the form, always in view; who pays is one grey line
             (the default lives in Connections with the image & video key). */}
          <div className="mkpin">
            <button className="btn primary" disabled={busy || run?.state === "making"} onClick={make}><Icon name="wand" size={14} />Make {n} {kind === "video" ? (n === 1 ? "video" : "videos") : (n === 1 ? "picture" : "pictures")}</button>
            <span className="tiny dim">{pay === "credits" ? (each !== undefined ? `about ${cents(each)} each` : walletOn() ? "Paid from your wallet" : "Billed to your own account") : `Billed by ${PROVIDER_NAME[pay]}`}{walletOn() && own.length > 0 && <> · <button className="linkbtn tiny" title="Pay this run another way" onClick={() => setPayPick(pay === "credits" ? own[0]! : "credits")}>{pay === "credits" ? `Use my ${PROVIDER_NAME[own[0]!]}` : "Use the wallet"}</button></>}</span>
          </div>
        </div>

        <div className="mkout">
          {!run ? <Empty icon="wand" title="Your versions show here" text={ref ? `Made like ${ref.company}'s ad, in your brand` : "Pick an ad you like, or just describe yours"} />
            : <>
                {run.state === "making" && <div className="tiny dim row" style={{ gap: 8, marginBottom: 10 }}><span className="spin" />{run.kind === "video" ? "Making the pictures, then the clips · about 2 minutes" : "Making · about 30 seconds"}</div>}
                {!run.live && <div className="tiny dim" style={{ marginBottom: 10 }} title="This copy of the app isn't connected to the image models, so it shows quick stand-ins">Stand-in versions (demo)</div>}
                <div className="mkgrid">{run.versions.map((v, i) => {
                  const m = (g.creatives.made ?? []).find((x) => x.id === `${run.job}-${i}`);
                  return (
                    <div key={i} className="mkver">
                      <div className="mkpic" style={{ aspectRatio: String(ratio) }}>
                        {v.video ? <video src={fileSrc(v.video)} poster={v.key ? fileSrc(v.key) : undefined} controls loop muted playsInline />
                          : v.key ? /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(v.key)} alt={`Version ${i + 1}`} />
                          : v.state === "failed" ? <span className="tiny dim">{v.error ?? "Failed"}</span> : <span className="spin" />}
                        {v.state === "animating" && <span className="mktag"><span className="spin" />Making the clip</span>}
                      </div>
                      {m && <div className="spread"><span className="tiny dim">Version {i + 1}</span>
                        {m.state === "approved" ? <button className="btn small" onClick={() => gtm.setMadeState([m.id], "draft")} title="Back to draft">Approved ✓</button>
                          : <button className="btn small primary" onClick={() => { gtm.setMadeState([m.id], "approved"); act.notify("Approved · in Approved creatives", "/creatives/library"); }}>Approve</button>}</div>}
                    </div>);
                })}</div>
              </>}
          {gone && <UndoBar text="Draft discarded" onUndo={() => gtm.restoreMade(gone)} onDone={() => setGone(null)} />}
          {made.length > 0 && <Section title={<>Drafts <span className="dim" style={{ fontWeight: 400 }}>{made.length}</span></>} action={<Link href="/creatives/library">Approved creatives</Link>}>
            <div className="mkgrid small">{made.slice(0, 12).map((m) => (
              <div key={m.id} className="mkver">
                <div className="mkpic" style={{ aspectRatio: String(SIZES.find((s) => s.id === m.size)?.ratio ?? 1) }}>
                  {m.video ? <video src={fileSrc(m.video)} poster={fileSrc(m.key)} muted loop playsInline onMouseEnter={(e) => void e.currentTarget.play()} onMouseLeave={(e) => e.currentTarget.pause()} />
                    : /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(m.key)} alt={m.headline} />}
                </div>
                <div className="spread"><span className="tiny dim mkclamp" title={m.brief}>{m.headline}</span>
                  <span className="row" style={{ gap: 4 }}><button className="btn ghost small" title="Discard" onClick={() => { gtm.removeMade([m.id]); setGone([m]); }}><Icon name="x" size={12} /></button>
                    <button className="btn small" onClick={() => gtm.setMadeState([m.id], "approved")}>Approve</button></span></div>
              </div>))}</div>
          </Section>}
        </div>
      </div>
    </>
  );
}
