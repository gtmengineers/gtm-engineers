"use client";
// Approved creatives: every creative you've approved, pictures and videos, grouped by where it runs: LinkedIn,
// Meta ads, Google ads, Newsletter. Each shows where it came from; open one to download.
import Link from "next/link";
import { useState } from "react";
import { AgentPage, SIZES, Tile } from "@/components/gtm-ui";
import { Icon } from "@/components/icons";
import { Empty, PageHeader, Section } from "@/components/ui";
import { useGtm, type Gtm, type MadeAd } from "@/lib/gtm";
import { EngineApproved } from "@/components/ad-engine";
import { MetaPublish } from "@/app/connections/meta-publish";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense } from "react";
import { MadeCard, madeChannel } from "@/components/made-ad";

type Creative = Gtm["creatives"]["items"][number];
const CHANNELS = [
  { id: "linkedin", label: "LinkedIn", match: (w: string) => w.startsWith("LinkedIn") },
  { id: "meta", label: "Meta ads", match: (w: string) => w === "Meta feed" || w === "Stories & Reels" },
  { id: "google", label: "Google ads", match: (w: string) => w === "Google ads" },
  { id: "newsletter", label: "Newsletter", match: (w: string) => w === "Newsletter" },
] as const;
const runsOn = (c: Creative, ch: (typeof CHANNELS)[number]) => c.sizes.some((z) => ch.match(SIZES[z].where));
/** Made ads run where their size is for (Make an ad: LinkedIn; creative sets: LinkedIn, Meta or Google). */
const madeOn = (m: MadeAd, ch: (typeof CHANNELS)[number]) => madeChannel(m.size) === ch.label;

export default function ApprovedCreativesPage() { return <Suspense><ApprovedCreatives /></Suspense>; }

function ApprovedCreatives() {
  const qs = useSearchParams(); const router = useRouter(); const tab = qs.get("tab") === "running" ? "running" : "approved";
  const g = useGtm(); const [f, setF] = useState<string>("all"); const [kind, setKind] = useState<"all" | "image" | "video">("all"); const [fromEngine, setFromEngine] = useState(0);
  const approved = g.creatives.items.filter((c) => c.state === "approved");
  const made = (g.creatives.made ?? []).filter((m) => m.state === "approved");
  const videos = made.filter((m) => m.kind === "video"); const pictures = approved.length + made.length - videos.length;
  const total = approved.length + made.length;
  const items = kind === "video" ? [] : approved; const madeShown = made.filter((m) => kind === "all" || m.kind === kind);
  const groups = CHANNELS.map((ch) => ({ ch, list: items.filter((c) => runsOn(c, ch)), made: madeShown.filter((m) => madeOn(m, ch)) }));
  const shown = groups.filter((x) => (x.list.length || x.made.length) && (f === "all" || x.ch.id === f));
  const usedIn = (c: Creative): [string, string] | null => {
    if (c.forKind === "post") { const p = g.social.posts.find((x) => x.id === c.forId); return p ? [`LinkedIn post: ${p.title}`, `/social/write?id=${p.id}`] : null; }
    if (c.forKind === "issue") { const i = g.newsletter.issues.find((x) => x.id === c.forId); return i ? [`Newsletter #${i.no}`, `/newsletter/i/${i.id}`] : null; }
    const set = g.creatives.campaigns.find((x) => x.id === c.campaignId); return set ? [`Set: ${set.title}`, `/creatives/sets?c=${set.id}`] : null;
  };
  return (
    <AgentPage>
      <PageHeader title="Approved creatives" sub={tab === "running" ? "Ads you uploaded to Meta: the media buyer, every change with Undo, and what won" : total + fromEngine ? <span title="Every picture and video you've approved, grouped by where it runs">{total + fromEngine} approved · by where it runs</span> : undefined} />
      <div className="chips apchips" role="tablist" aria-label="View" style={{ marginBottom: 20 }}>
        <button role="tab" aria-selected={tab === "approved"} className={tab === "approved" ? "on" : ""} onClick={() => router.replace("/creatives/library")}><Icon name="inbox" size={13} />Approved</button>
        <button role="tab" aria-selected={tab === "running"} className={tab === "running" ? "on" : ""} onClick={() => router.replace("/creatives/library?tab=running")}><Icon name="megaphone" size={13} />Running on Meta</button>
      </div>
      {tab === "running" ? <div className="meta-work"><MetaPublish part="work" /></div> : <>
      <EngineApproved onCount={setFromEngine} />
      {total === 0 && fromEngine > 0 ? null : total === 0 ? <Empty icon="image" title="Nothing approved yet" text="Approve a creative or an ad and it lands here" action={<div className="row" style={{ gap: 8, justifyContent: "center" }}><Link className="btn small" href="/creatives/ads">Make an ad</Link><Link className="btn small" href="/creatives/sets">Open creative sets</Link></div>} /> : <>
        <div className="row" style={{ gap: 12, marginBottom: 20, flexWrap: "wrap" }}>
          <div className="chips apchips" role="group" aria-label="Kind">
            <button className={kind === "all" ? "on" : ""} onClick={() => setKind("all")}>All {total}</button>
            <button className={kind === "image" ? "on" : ""} disabled={!pictures} onClick={() => setKind("image")}><Icon name="image" size={13} />Pictures {pictures}</button>
            <button className={kind === "video" ? "on" : ""} disabled={!videos.length} onClick={() => setKind("video")}><Icon name="video" size={13} />Videos {videos.length}</button>
          </div>
          <div className="chips" role="group" aria-label="Where it runs">
            <button className={f === "all" ? "on" : ""} onClick={() => setF("all")}>Everywhere</button>
            {groups.map(({ ch, list, made: m }) => <button key={ch.id} className={f === ch.id ? "on" : ""} disabled={!list.length && !m.length} onClick={() => setF(ch.id)}>{ch.label} {list.length + m.length}</button>)}
          </div>
        </div>
        {shown.length === 0 && <Empty icon="image" title="Nothing here yet" text={kind === "video" ? "Make a video ad and approve it" : "Try another filter"} action={kind === "video" ? <Link className="btn small" href="/creatives/ads">Make an ad</Link> : undefined} />}
        {shown.map(({ ch, list, made: m }) => (
          <Section key={ch.id} title={<>{ch.label} <span className="dim" style={{ fontWeight: 400 }}>{list.length + m.length}</span></>} action={<span className="tiny dim" title="Sizes, download, edit, send to Meta">Open one to download or send</span>}>
            <div className="cgrid">
              {m.map((x) => <MadeTile key={x.id} m={x} />)}
              {list.map((c) => { const u = usedIn(c); return (
                <div key={c.id} className="col" style={{ gap: 8, minWidth: 0 }}>
                  <Tile c={c} />
                  <span className="tiny dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>Used in {u ? <Link href={u[1]} title={u[0]}>{u[0]}</Link> : "nothing yet"}</span>
                </div>); })}
            </div>
          </Section>))}
      </>}
      </>}
    </AgentPage>
  );
}

/** A made ad (Make an ad or a creative set): opens its creative page (sizes, download all, edit, send to Meta). */
function MadeTile({ m }: { m: MadeAd }) {
  const g = useGtm(); const set = m.campaignId ? g.creatives.campaigns.find((c) => c.id === m.campaignId) : undefined;
  return (
    <div className="col" style={{ gap: 8, minWidth: 0 }}>
      <MadeCard m={m} />
      <span className="tiny dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>From {set ? <Link href={`/creatives/sets?c=${set.id}`}>Set: {set.title}</Link> : <Link href="/creatives/ads">Make an ad</Link>}{m.refCompany ? <>, like {m.refId ? <Link href={`/creatives/ad-library?ad=${m.refId}`}>{m.refCompany}&apos;s ad</Link> : `${m.refCompany}'s ad`}</> : null}</span>
      {/* A landing page that says what this ad says (Pages › New page reads ?from=ad&ad=<id>). */}
      <Link className="btn small" href={`/pages/new?from=ad&ad=${encodeURIComponent(m.id)}&text=${encodeURIComponent([m.headline, m.brief].filter(Boolean).join(". ").slice(0, 600))}`} style={{ justifySelf: "start" }} title="A landing page that says what this ad says"><Icon name="file" size={13} />Make a page for this ad</Link>
    </div>
  );
}
