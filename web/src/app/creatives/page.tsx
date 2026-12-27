"use client";
// Creatives: makes on-brand images and videos for every agent (Social posts, Newsletter headers, Ads later).
// Overview: ready-to-make ideas from the workspace's own data first (a post that did well, a page just approved, a
// competitor ad, a product), then what needs you. Setup is one slim line. Brand and What you sell live under Company.
import { AgentHomeHead, StartCards, type StartCard } from "@/components/agent-home";
import { TurnList, useTurnItems } from "@/components/turn-list";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect, useState } from "react";
import { AgentPage, Tile, UndoBar, useFirstVisit } from "@/components/gtm-ui";
import { Section, Working } from "@/components/ui";
import { gtm, useGtm } from "@/lib/gtm";
import { useStore } from "@/lib/store";
import { useLiveSets } from "@/lib/gtm/sets-live";
import { MadeCard } from "@/components/made-ad";

export default function Creatives() { return <AgentPage><Suspense><Body /></Suspense></AgentPage>; }

function Body() {
  const g = useGtm(); useStore(); const cr = g.creatives; const router = useRouter(); const q = useSearchParams(); const first = useFirstVisit("creatives");
  const [undo, setUndo] = useState<{ items: string[]; made: string[] } | null>(null); const turn = useTurnItems("creatives"); useLiveSets(g);
  // One blue button: the first "Your turn" row when there is one, else "New creative set".
  const newSet = <Link className={`btn ${turn.length ? "" : "primary"}`} href="/creatives/sets?new=1">New creative set</Link>;
  // Redirects old /creatives?c= or ?idea= links (toasts, Competitors' "Make one like it") to Creative sets.
  const fwd = q.get("c") || q.get("idea") ? `/creatives/sets?${q.toString()}` : null;
  useEffect(() => { if (fwd) router.replace(fwd); }, [fwd, router]);
  if (fwd) return null;
  const header = <AgentHomeHead agent="creatives" name="Creatives" extra={cr.brand ? `${cr.campaigns.length} set${cr.campaigns.length === 1 ? "" : "s"} · ${cr.items.filter((c) => c.state === "approved").length} approved` : "Reading your brand…"} actions={newSet} />;
  // Before the brand is read, the page still leads with what needs you and the ways to start (in a fresh browser the
  // site read may never finish).
  if (!cr.brand) return <>{header}<StartCards agent="creatives" items={CR_START} max={5} /><TurnList agent="creatives" /></>;
  const making = cr.campaigns.filter((c) => c.making);
  const madeOf = (id: string) => (cr.made ?? []).filter((m) => m.campaignId === id);
  const latest = cr.campaigns.find((c) => !c.making && (c.creativeIds.length || madeOf(c.id).length));
  // The set with the most drafts waiting: approved in one go, with undo. Live sets' drafts are made pictures.
  const pending = cr.campaigns.map((c) => ({ c, ids: c.creativeIds.filter((id) => cr.items.find((x) => x.id === id)?.state === "draft"), made: madeOf(c.id).filter((m) => m.state === "draft").map((m) => m.id) }))
    .map((x) => ({ ...x, n: x.ids.length + x.made.length })).filter((x) => x.n).sort((x, y) => y.n - x.n)[0];
  // First visit: the variants already made from their brand (the first run's, else the latest set's).
  const starters = (g.firstRun.creativeIds.length ? g.firstRun.creativeIds : latest?.creativeIds ?? []).map((id) => cr.items.find((x) => x.id === id)).filter(Boolean).slice(0, 3) as typeof cr.items;
  const steps = [
    { label: "Read your brand", done: true },
    { label: "Check your brand", done: cr.brand.confirmed, href: "/company/brand", why: "Every image uses it" },
    { label: "Add what you sell", done: cr.products.length > 0, href: "/company/brand#products", why: "For product pictures and the right names" },
    { label: "Approve your first creative", done: cr.items.some((c) => c.state === "approved") || (cr.made ?? []).some((m) => m.state === "approved"), href: starters[0] ? `/creatives/c/${starters[0].id}` : undefined },
  ];
  const progress = making.length > 0 && <div className="col" style={{ gap: 4 }}>
    {making.map((c) => <Working key={c.id}>Making creatives for “{c.title}” · {c.jobs ? `${madeOf(c.id).length + (c.failed ?? 0)} of ${madeOf(c.id).length + (c.failed ?? 0) + c.jobs.length} done` : `${c.creativeIds.length} of ${c.variants ?? 4} variants done`}</Working>)}
  </div>;

  if (first && starters.length) return (
    <>
      <AgentHomeHead agent="creatives" name="Creatives" extra={`Made with ${cr.brand.logoText}'s colors, fonts and logo`} actions={newSet} />
      <StartCards agent="creatives" items={CR_START} max={5} />
      <TurnList agent="creatives" />
      <SetupLine steps={steps} />
      <Section title={<>Made for you <span className="dim" style={{ fontWeight: 400 }}>{starters.length}</span></>} action={<Link href="/creatives/sets">All sets</Link>}>
        {progress}
        <div className="cgrid crsmall">{starters.map((x) => <Tile key={x.id} c={x} />)}</div>
      </Section>
    </>
  );

  return (
    <>
      <AgentHomeHead agent="creatives" name="Creatives" extra={`${cr.campaigns.length} set${cr.campaigns.length === 1 ? "" : "s"} · ${cr.items.filter((c) => c.state === "approved").length + (cr.made ?? []).filter((m) => m.state === "approved").length} approved`}
        actions={pending && cr.brand.confirmed ? <button className={`btn ${turn.length ? "" : "primary"}`} title={`Approves the ${pending.n} drafts in “${pending.c.title}”; you can undo`} onClick={() => { gtm.approveCreatives(pending.ids); gtm.setMadeState(pending.made, "approved"); setUndo({ items: pending.ids, made: pending.made }); }}>Approve set ({pending.n})</button> : newSet} />
      <StartCards agent="creatives" items={CR_START} max={5} />
      <TurnList agent="creatives" />
      {undo && <UndoBar text={`${undo.items.length + undo.made.length} creatives approved`} onUndo={() => { gtm.unapproveCreatives(undo.items); gtm.setMadeState(undo.made, "draft"); }} onDone={() => setUndo(null)} />}
      <SetupLine steps={steps} />
      {progress}

      {latest && <Section title={<>{latest.title} <span className="dim" style={{ fontWeight: 400 }} title="Where this set runs">· For {latest.where.join(" · ")}</span></>} action={<Link href={`/creatives/sets?c=${latest.id}`}>All sets</Link>}>
        <div className="cgrid crsmall">{madeOf(latest.id).slice(0, 4).map((m) => <MadeCard key={m.id} m={m} />)}{latest.creativeIds.slice(0, Math.max(0, 4 - madeOf(latest.id).length)).map((id) => cr.items.find((x) => x.id === id)).filter(Boolean).map((x) => <Tile key={x!.id} c={x!} />)}</div>
      </Section>}
    </>
  );
}

/** The ways to start something in Creatives (the home's cards). */
const CR_START: StartCard[] = [
  { href: "/creatives/video?step=clip", icon: "video", label: "Edit a talking-head video", line: "Upload a clip; Claude edits it", cta: "Upload a clip", img: "/cards/cr-video.jpg" },
  { href: "/creatives/ads", icon: "wand", label: "Make an ad", line: "From your website: buyers, rivals, ideas", cta: "Make an ad", img: "/cards/cr-ad.jpg" },
  { href: "/creatives/sets?new=1", icon: "layers", label: "New creative set", line: "One message, every ad size", cta: "New set", img: "/cards/cr-sizes.jpg" },
  { href: "/creatives/ad-library", icon: "grid", label: "Review competitor ads", line: "Real B2B ads, to make one like", cta: "Browse ads", img: "/cards/cr-adlib.jpg" },
  { href: "/creatives/webinars", icon: "users", label: "Cut a webinar into clips", line: "Short clips from a recording", cta: "Upload webinar", img: "/cards/cr-webinar.jpg" },
];

type Step = { label: string; done: boolean; href?: string; why?: string };
/** Setup as one slim line: "2 of 5 set up · Continue" goes to the first open step. */
function SetupLine({ steps }: { steps: Step[] }) {
  const done = steps.filter((x) => x.done).length; const next = steps.find((x) => !x.done && x.href);
  // The Connect card below already asks for the image generator, and the brand check is the first row of
  // "Waiting on you": don't ask twice.
  if (done === steps.length || next?.href === "/creatives/settings" || next?.href === "/company/brand") return null;
  return (
    <div className="crsetup" title={steps.map((x) => `${x.done ? "✓" : "○"} ${x.label}`).join("\n")}>
      <span className="crbar"><i style={{ width: `${(done / steps.length) * 100}%` }} /></span>
      <span className="small"><b>{done} of {steps.length}</b> set up{next ? <> · next: {next.label}</> : null}</span>
      {next?.href && <Link className="btn small" href={next.href}>Continue</Link>}
    </div>
  );
}
