"use client";
// One made creative: the picture or clip, its other sizes, download (one or all), edit the words
// (Make an ad, prefilled), send it to Meta paused (the way the ad engine's recipe does), approve or unapprove.
// LinkedIn and Google ads can't be sent from here yet, so they're not offered: download and upload there.
import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { AgentPage } from "@/components/gtm-ui";
import { Icon } from "@/components/icons";
import { Empty, ErrorLine, PageHeader, Status } from "@/components/ui";
import { atLabel, gtm, useGtm, type MadeAd } from "@/lib/gtm";
import { fileSrc } from "@/lib/ad-library";
import { act } from "@/lib/store";
import { MADE_RATIO, madeChannel, madeSizeName } from "@/components/made-ad";

const CTAS = ["LEARN_MORE", "SIGN_UP", "BOOK_NOW", "GET_QUOTE", "CONTACT_US", "DOWNLOAD", "SUBSCRIBE", "APPLY_NOW", "REQUEST_TIME"];
const fileName = (m: MadeAd) => `${(m.headline || "ad").replace(/\W+/g, "-").slice(0, 40)}-${m.size}.${m.video ? "mp4" : "jpg"}`;
function download(m: MadeAd) {
  const a = document.createElement("a"); a.href = fileSrc(m.video ?? m.key); a.download = fileName(m); document.body.appendChild(a); a.click(); a.remove();
}

export default function MadeCreativePage() {
  const g = useGtm(); const router = useRouter(); const { id } = useParams<{ id: string }>();
  const all = g.creatives.made ?? []; const m = all.find((x) => x.id === decodeURIComponent(id));
  if (!m) return <AgentPage><Empty icon="image" title="Not found" text="It may have been discarded" action={<Link className="btn small" href="/creatives/library">Approved creatives</Link>} /></AgentPage>;
  // Its other sizes: the same set and variant.
  const sizes = m.campaignId ? all.filter((x) => x.campaignId === m.campaignId && x.variant === m.variant) : [m];
  const set = m.campaignId ? g.creatives.campaigns.find((c) => c.id === m.campaignId) : undefined;
  const back: [string, string] = m.state === "approved" ? ["/creatives/library", "Approved creatives"] : set ? [`/creatives/sets?c=${set.id}`, set.title] : ["/creatives/ads?mode=words", "Make an ad"];
  const edit = `/creatives/ads?${new URLSearchParams({ mode: "words", h: m.headline, b: m.brief, size: m.size })}`;
  return (
    <AgentPage>
      <PageHeader back={back} title={m.headline || "Ad"}
        sub={<span className="row" style={{ gap: 12 }}><Status tone={m.state === "approved" ? "good" : "mute"}>{m.state === "approved" ? "Approved" : "Draft"}</Status><span>{m.kind === "video" ? "Video · 6 s" : madeSizeName(m.size)} · {madeChannel(m.size)}</span><span className="dim">{atLabel(m.at)}</span></span>}
        actions={<>
          <button className="btn ghost" onClick={() => download(m)}><Icon name="down" size={14} />Download</button>
          {sizes.length > 1 && <button className="btn ghost" title="Every size of this variant" onClick={() => sizes.forEach((x, i) => setTimeout(() => download(x), i * 400))}>Download all {sizes.length}</button>}
          <Link className="btn ghost" href={edit} title="Make it again with your changes">Edit words</Link>
          {m.state === "approved"
            ? <button className="btn" onClick={() => { gtm.setMadeState([m.id], "draft"); act.notify("Back to draft"); router.push(back[0] === "/creatives/library" ? (set ? `/creatives/sets?c=${set.id}` : "/creatives/ads?mode=words") : back[0]); }}>Unapprove</button>
            : <button className="btn primary" onClick={() => { gtm.setMadeState([m.id], "approved"); act.notify("Approved · in Approved creatives", "/creatives/library"); }}>Approve</button>}
        </>} />
      <div className="ed">
        <div className="edmain">
          {sizes.length > 1 && <div className="chips" role="group" aria-label="Sizes">{sizes.map((x) => <Link key={x.id} href={`/creatives/library/${encodeURIComponent(x.id)}`} className={x.id === m.id ? "on" : ""} title={x.size}>{madeChannel(x.size)} {madeSizeName(x.size)}</Link>)}</div>}
          <div className="edcanvas">
            <span style={{ display: "block", width: "100%", maxWidth: (MADE_RATIO[m.size] ?? 1) >= 1 ? 560 : 380, aspectRatio: String(MADE_RATIO[m.size] ?? 1), background: "var(--n50)", borderRadius: 8, overflow: "hidden" }}>
              {m.video ? <video src={fileSrc(m.video)} poster={fileSrc(m.key)} controls loop muted playsInline style={{ width: "100%", height: "100%", objectFit: "contain" }} />
                : /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(m.key)} alt={m.headline} style={{ width: "100%", height: "100%", objectFit: "contain" }} />}
            </span>
          </div>
        </div>
        <aside className="edside">
          <div className="edgrp">
            <h2>Words</h2>
            <span className="small">{m.headline || <span className="dim">No words on it</span>}</span>
            {m.brief && <span className="tiny dim">{m.brief}</span>}
            <span className="tiny dim">From {set ? <Link href={`/creatives/sets?c=${set.id}`}>Set: {set.title}</Link> : <Link href="/creatives/ads">Make an ad</Link>}{m.refCompany ? <>, like {m.refCompany}&apos;s ad</> : null}</span>
          </div>
          {m.state === "approved" && m.kind === "image" && <MetaSend m={m} />}
          {m.state === "approved" && <div className="edgrp">
            <h2>Landing page</h2>
            <Link className="btn small" style={{ alignSelf: "flex-start" }} href={`/pages/new?from=ad&ad=${encodeURIComponent(m.id)}&text=${encodeURIComponent([m.headline, m.brief].filter(Boolean).join(". ").slice(0, 600))}`} title="A landing page that says what this ad says"><Icon name="file" size={13} />Make a page for this ad</Link>
          </div>}
        </aside>
      </div>
    </AgentPage>
  );
}

/** Upload to Meta, paused: the same queue and checks as the ad engine's recipe (pipeline/meta/publish.ts askUpload). */
function MetaSend({ m }: { m: MadeAd }) {
  const [meta, setMeta] = useState<any>(null); const [adSet, setAdSet] = useState(""); const [cta, setCta] = useState("LEARN_MORE");
  const [text, setText] = useState(m.headline); const [link, setLink] = useState(""); const [busy, setBusy] = useState(false); const [msg, setMsg] = useState<{ bad?: boolean; text: string } | null>(null);
  useEffect(() => { void fetch("/api/ads/engine?view=meta", { cache: "no-store" }).then((r) => r.json()).then((b) => { setMeta(b); if (b.adSets?.[0]) setAdSet(b.adSets[0].id); }).catch(() => setMeta({})); }, []);
  const ok = meta?.meta?.connected && meta.meta.status === "ok";
  const send = async () => {
    setBusy(true); setMsg(null);
    const r = await fetch("/api/ads/engine", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action: "upload", imageKey: m.key, adSetId: adSet, headline: m.headline || text.slice(0, 80), primaryText: text, link, cta }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {};
    setMsg(r?.ok ? { text: "Queued · it uploads paused within a minute" } : { bad: true, text: j.error ?? "Couldn't send it · try again" }); setBusy(false);
  };
  if (!meta) return null;
  return (
    <div className="edgrp">
      <h2>Send to Meta (paused)</h2>
      {!ok ? <span className="small">Connect Meta first · <Link href="/connections#meta-publish">Connections › Publish ads</Link></span> : <>
        <span className="row" style={{ gap: 6, flexWrap: "wrap" }}>
          <select className="input" style={{ width: "auto" }} value={adSet} onChange={(e) => setAdSet(e.target.value)} aria-label="Ad set">{(meta.adSets ?? []).map((s: any) => <option key={s.id} value={s.id}>{s.name}{s.campaign ? ` · ${s.campaign}` : ""}</option>)}</select>
          <select className="input" style={{ width: "auto" }} value={cta} onChange={(e) => setCta(e.target.value)} aria-label="Button">{CTAS.map((x) => <option key={x} value={x}>{x.replace(/_/g, " ").toLowerCase().replace(/^./, (k) => k.toUpperCase())}</option>)}</select>
        </span>
        <input className="input" value={text} onChange={(e) => setText(e.target.value)} placeholder="Primary text" aria-label="Primary text" />
        <input className="input" value={link} onChange={(e) => setLink(e.target.value)} placeholder="https://… landing page" aria-label="Landing page" />
        <span className="row" style={{ gap: 8 }}><button className="btn primary small" disabled={busy || !adSet || !text.trim() || !/^https:\/\//.test(link)} onClick={() => void send()}>Upload paused</button><span className="tiny dim">You turn it on in Approved creatives › Running on Meta</span></span>
        {msg && (msg.bad ? <ErrorLine>{msg.text}</ErrorLine> : <span className="tiny dim">{msg.text}</span>)}
      </>}
    </div>
  );
}
