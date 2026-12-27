"use client";
import { t, tx } from "@/lib/i18n";

// PR & Media's finding artifacts: Story ideas (brief doc), Journalists (table; filters at full width), one Journalist,
// Podcasts, Reviews and lists, Coverage. Variants come from the artifact id ("journalists:empty").
import { RiCheckLine, RiExternalLinkLine, RiSearchLine } from "@remixicon/react";
import { useState } from "react";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Status, useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, Tabs } from "../../linkedin/_shared/panels";
import { Ask, Line, Warn } from "../../linkedin/_shared/cards";
import { postMsgs } from "../../linkedin/_shared/chat";
import { useWide } from "./wide";
import type { PrFindView, PrJournalist as Journalist } from "@/contracts/pr";

const pr = (say: string) => ({ from: "pr" as const, say });
/** A story's source as a link, when it is one (a URL or a bare domain). */
const sourceHref = (src: string) => (/^https?:\/\//.test(src) ? src : /^[\w-]+(\.[\w-]+)+(\/\S*)?$/.test(src) ? `https://${src}` : null);

/** Demo: "Find email" turns into the result (found, refunded if not), with Undo. Price text stays as it was. */
function FindEmail() {
  const [on, setOn] = useState(false);
  return on ? <Done onUndo={() => setOn(false)}>{t("Looking · refunded if none is found")}</Done> : <Quiet onClick={() => setOn(true)}>{t("Find email · $0.01")}</Quiet>;
}

/** Add a mention by its link: a field in place, then the mention is listed. */
function AddByLink({ label, onAdd }: { label: string; onAdd: (url: string) => void }) {
  const [v, setV] = useState<string | null>(null);
  const add = () => { const u = v?.trim(); if (u) onAdd(u); setV(null); };
  if (v === null) return <Primary label={tx(label)} variant="secondary" onClick={() => setV("")} />;
  return (
    <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); add(); }}>
      <input type="url" inputMode="url" spellCheck={false} autoCorrect="off" autoCapitalize="off" aria-label={t("Link to the mention")} autoFocus placeholder="https://" value={v} onChange={(e) => setV(e.target.value)} className="h-11 min-w-56 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-9" />
      <Primary label={t("Add mention")} variant="secondary" onClick={add} />
      <Primary label={t("Cancel")} variant="ghost" onClick={() => setV(null)} />
    </form>
  );
}

// ------------------------------------------------------------------ Story ideas
export function IdeasView({ variant }: { variant?: string }) {
  const F = useView("pr.find").data?.summary;
  return F ? <IdeasViewBody variant={variant} F={F} /> : <Skeleton rows={5} />;
}
function IdeasViewBody({ variant, F }: { variant?: string; F: PrFindView["summary"] }) {
  const { openArtifact } = useFrame();
  const [gone, setGone] = useState<Set<string>>(new Set());
  if (variant === "loading") return <><PanelTitle title={t("Today's story ideas")} sub={t("Reading today's news…")} /><Skeleton rows={4} /></>;
  if (variant === "empty") return <><PanelTitle title={t("Today's story ideas")} sub={t("Sun Dec 6")} /><Empty agent="pr" title={t("No story fits your topics today.")} line={t("I'll look again tomorrow at 6:40 AM.")} /></>;
  return (
    <div className="flex flex-col gap-5">
      <PanelTitle title={t("Today's story ideas")} sub={t("Sun Dec 6 · 4 ideas · contract AI, legal ops, procurement · from news search")} />
      {variant === "ai-failed" && <Warn>{t("Angles didn't write (your AI didn't answer).")} <b className="font-medium">{t("Write angles again")}</b></Warn>}
      {F.ideas.map((i, n) => gone.has(i.id) ? (
        <div key={i.id} className="flex items-center gap-2 px-1 text-body-2-regular text-text-tertiary">{"Dismissed:"} {i.headline}<Quiet onClick={() => setGone(new Set([...gone].filter((x) => x !== i.id)))}>{t("Undo")}</Quiet></div>
      ) : (
        <article key={i.id} className="flex flex-col gap-2 border-b border-separator-border px-1 pb-5 last:border-b-0">
          <p className="text-body-2-regular text-text-tertiary">{i.outlet} · {i.fresh}</p>
          <h3 className="text-headline-medium text-text-primary">{i.headline}</h3>
          <p className="text-body-regular text-text-secondary"><span className="text-text-primary">{t("Why it fits:")} </span>{i.why}</p>
          <p className="text-body-regular text-text-secondary"><span className="text-text-primary">{"Angle:"} </span>{variant === "ai-failed" && n > 1 ? <span className="text-text-tertiary">{t("Not written yet")}</span> : i.angle}</p>
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <Primary label={t("Draft pitch")} variant={n ? "secondary" : "primary"} onClick={() => openArtifact("pitch:writing")} />
            <span className="text-body-2-regular text-text-tertiary">{t("Pitch to: Legal tech press (6)")}</span>
            <Quiet onClick={() => setGone(new Set([...gone, i.id]))}>{t("Dismiss")}</Quiet>
            {sourceHref(i.source) && <a href={sourceHref(i.source)!} target="_blank" rel="noreferrer" aria-label={t("Open {source}", { source: i.source })} className="inline-flex min-h-11 items-center justify-center rounded-lg px-2.5 text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary lg:min-h-8"><RiExternalLinkLine className="size-4" aria-hidden /></a>}
          </div>
        </article>
      ))}
    </div>
  );
}

// ------------------------------------------------------------------ Journalists
const emailCell = (j: Journalist) => j.email === "found" ? <Status size="sm">{t("Email found")}</Status> : j.email === "none" ? <Status size="sm">{t("No email · not charged")}</Status> : <FindEmail />;

export function JournalistsView({ variant }: { variant?: string }) {
  const F = useView("pr.find").data?.summary;
  return F ? <JournalistsViewBody variant={variant} F={F} /> : <Skeleton rows={5} />;
}
function JournalistsViewBody({ variant, F }: { variant?: string; F: PrFindView["summary"] }) {
  const { state, openArtifact } = useFrame();
  const wide = useWide();
  const big = state.expanded && wide;
  const [list, setList] = useState("all");
  const [picked, setPicked] = useState<Set<string>>(new Set(variant === "picked" ? ["j1", "j2", "j4", "j5", "j6", "j8"] : []));
  const [added, setAdded] = useState(variant === "added");
  const [page, setPage] = useState(1);
  if (variant === "loading") return <><PanelTitle title={t("Journalists")} sub={t("Searching articles from the last 90 days…")} /><Skeleton rows={6} /></>;
  if (variant === "empty") return <><PanelTitle title={t("Journalists")} /><Empty agent="pr" title={t("No journalists yet")} line={t("I search articles from the last 90 days and find who wrote them.")} action={<Primary label={t("Find journalists")} price="$0.03" onClick={() => openArtifact("journalists")} />} /></>;
  if (variant === "none") return <><PanelTitle title={t("Journalists")} sub={t("“clause analytics”")} /><Empty agent="pr" title={t("No one wrote about “clause analytics” lately.")} line={t("Try a wider topic, like contract AI or legal ops.")} action={<Primary label={t("Search contract AI")} price="$0.03" onClick={() => openArtifact("journalists")} />} /></>;
  const all = variant === "huge" ? [...F.journalists, ...F.more, ...F.more.slice(0, 1).map((j) => ({ ...j, id: `${j.id}x`, name: "Noah Fischer", outlet: "Legal Dive" }))] : [...F.journalists, ...F.more];
  const filtered = all.filter((j) => list === "all" || j.lists.includes(list));
  const rows = page > 1 ? [...filtered].reverse() : filtered; // demo: the next page of the same made-up search
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Journalists")} sub={t("{value1} found · “contract AI” · articles from the last 90 days · journalist database", { value1: variant === "huge" ? "248" : "24" })} right={added ? <Done onUndo={() => setAdded(false)}>{t("{value1} added to Legal tech press", { value1: picked.size || 8 })}</Done> : <Primary label={picked.size ? t("Add {size} to a list", { size: picked.size }) : t("New list")} variant={picked.size ? "primary" : "secondary"} onClick={() => picked.size && setAdded(true)} />} />
      {variant === "running" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Finding emails · 5 of 8 · $0.01 each, refunded when none is found")}</p>}
      <Tabs items={[["all", t("All · 24")], ["Legal tech press", t("Legal tech press · 4")], ["Funding press", t("Funding press · 2")]]} value={list} onChange={setList} />
      {big && (
        <div className="flex flex-wrap items-center gap-2 px-1">
          <label className="flex h-10 min-w-56 flex-1 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default"><RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden /><input aria-label={t("Search journalists")} placeholder={t("Name, outlet or beat")} className="min-w-0 flex-1 bg-transparent text-body-regular outline-none" /></label>
          {["Outlet", "Beat", "Wrote in the last 30 days", "Email found", "Not in cool-down"].map((f) => <button key={f} type="button" className="h-10 rounded-full px-3 text-body-2-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-default">{f}</button>)}
        </div>
      )}
      <div className="overflow-hidden rounded-2xl bg-background-secondary-default">
        {big && <div className="grid grid-cols-[32px_1.3fr_1fr_1.1fr_1.8fr_0.9fr_0.8fr] gap-3 border-b border-separator-border px-3 py-2 text-caption-1-medium text-text-tertiary uppercase"><span /><span>{t("Name")}</span><span>{t("Outlet")}</span><span>{t("Beat")}</span><span>{t("Latest article")}</span><span>{t("Email")}</span><span>{t("Cool-down")}</span></div>}
        {rows.map((j) => (
          <div key={j.id} className={cx("min-w-0 border-b border-separator-border px-3 py-2.5 last:border-b-0", big ? "grid grid-cols-[32px_1.3fr_1fr_1.1fr_1.8fr_0.9fr_0.8fr] items-center gap-3" : "flex items-start gap-3")}>
            <Checkbox aria-label={t("Pick {name}", { name: j.name })} isSelected={picked.has(j.id)} onChange={(v) => { const n = new Set(picked); if (v) n.add(j.id); else n.delete(j.id); setPicked(n); }} />
            <button type="button" onClick={() => openArtifact(`journalist:${j.id}`)} className="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 text-start">
              {/* eslint-disable-next-line @next/next/no-img-element */}
              <img src={j.photo} alt="" className="size-8 shrink-0 rounded-full object-cover" />
              <span className="flex min-w-0 flex-col"><span className="truncate text-body-medium text-text-primary hover:underline">{j.name}</span>{!big && <span className="truncate text-body-2-regular text-text-tertiary">{j.outlet} · {j.beat}</span>}{!big && <span className="truncate text-body-2-regular text-text-tertiary">{t("Latest: {value1} · {value2}", { value1: j.latest, value2: j.latestDate })}</span>}</span>
            </button>
            {big ? <>
              <span className="truncate text-body-regular text-text-secondary">{j.outlet}</span>
              <span className="truncate text-body-regular text-text-secondary">{j.beat}</span>
              <span className="truncate text-body-regular text-text-secondary" title={j.latest}>{j.latest} <span className="text-text-tertiary">· {j.latestDate}</span></span>
              <span>{emailCell(j)}</span>
              <span className="text-body-2-regular text-text-tertiary tabular-nums">{j.cool ? t("Until {cool}", { cool: j.cool }) : "—"}</span>
            </> : <span className="shrink-0 pt-1">{j.cool ? <Status size="sm">{t("Cool-down to {value1}", { value1: j.cool })}</Status> : j.email === "found" ? <Status size="sm">{t("Email")}</Status> : null}</span>}
          </div>
        ))}
      </div>
      <div className="flex items-center justify-between px-1 text-body-2-regular text-text-tertiary"><span>{variant === "huge" ? t("{value1}–{value2} of 248", { value1: (page - 1) * 25 + 1, value2: page * 25 }) : t("{length} of {value1}", { length: rows.length, value1: F.journalists.length + F.more.length })}</span>{variant === "huge" && <span className="flex gap-1"><Primary label={t("Previous")} variant="ghost" disabled={page === 1} onClick={() => setPage(page - 1)} /><Primary label={t("Next 25")} variant="secondary" disabled={page * 25 >= 248} onClick={() => setPage(page + 1)} /></span>}</div>
    </div>
  );
}

// One journalist: see journalist.tsx (a ThingPage with an at-a-glance Overview).

// ------------------------------------------------------------------ Podcasts
export function PodcastsView({ variant }: { variant?: string }) {
  const F = useView("pr.find").data?.summary;
  return F ? <PodcastsViewBody variant={variant} F={F} /> : <Skeleton rows={5} />;
}
function PodcastsViewBody({ variant, F }: { variant?: string; F: PrFindView["summary"] }) {
  const { openArtifact } = useFrame();
  const [saved, setSaved] = useState<Set<string>>(new Set(["pd1"]));
  if (variant === "loading") return <><PanelTitle title={t("Podcasts")} sub={t("Searching podcasts on Spotify…")} /><Skeleton rows={4} /></>;
  if (variant === "empty") return <><PanelTitle title={t("Podcasts")} /><Empty agent="pr" title={t("No shows yet")} line={t("I find shows your buyers listen to, with the host's email.")} action={<Primary label={t("Find podcasts")} price="$0.012" onClick={() => openArtifact("podcasts")} />} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Podcasts")} sub={t("5 shows · legal ops, contracts · from Spotify")} right={<Primary label={t("Pitch 2 hosts")} variant="secondary" onClick={() => openArtifact("pitch:writing")} />} />
      <Group>
        {F.podcasts.map((p) => (
          <Row key={p.id} label={<span className="flex items-center gap-2">{p.show}<Status size="sm">{t("{value1} fit", { value1: p.fit })}</Status></span>} sub={t("{host} · {eps} episodes · {note}", { host: p.host, eps: p.eps, note: p.note })}>
            <span className="flex items-center gap-1">
              {p.email === "found" ? <span className="text-body-2-regular text-text-tertiary">{t("Email found")}</span> : p.email === "none" ? <span className="text-body-2-regular text-text-tertiary">{t("No email")}</span> : <FindEmail />}
              <Primary label={saved.has(p.id) ? t("Saved") : t("Save host")} variant="ghost" onClick={() => setSaved(new Set([...saved, p.id]))} />
            </span>
          </Row>
        ))}
      </Group>
      <Group title={t("Booked")}><Row label="Legal Ops Leaders · Jan 14" sub="Guest sheet sent · Sarah Kim" value={<Status size="sm">{t("Booked")}</Status>} /></Group>
    </div>
  );
}

// ------------------------------------------------------------------ Reviews and lists
export function ReviewsView({ variant }: { variant?: string }) {
  const F = useView("pr.find").data?.summary;
  return F ? <ReviewsViewBody variant={variant} F={F} /> : <Skeleton rows={5} />;
}
function ReviewsViewBody({ variant, F }: { variant?: string; F: PrFindView["summary"] }) {
  const { openArtifact } = useFrame();
  const [steps, setSteps] = useState([true, true, false, false, false]);
  const [entered, setEntered] = useState(false);
  const many = variant === "enough";
  const [tab, setTab] = useState(variant === "lists" ? "lists" : variant === "launch" ? "launch" : "reviews");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Reviews and lists")} sub={t("G2 and Capterra · checked Dec 6 · $0.006 a check")} />
      <Tabs items={[["reviews", t("Reviews")], ["lists", t("Best-of lists")], ["launch", t("Product Hunt and awards")]]} value={tab} onChange={setTab} />
      {tab === "reviews" && <>
        <Group>
          {[["G2", many ? 14 : 7], ["Capterra", many ? 11 : 4]].map(([n, c]) => (
            <Row key={n} label={n} sub={Number(c) >= 10 ? t("Above the 10-review bar most lists use") : t("{value1} more to reach the 10-review bar most lists use", { value1: 10 - Number(c) })} value={<span className="flex w-36 items-center gap-2"><span className="block h-1.5 flex-1 overflow-hidden rounded-full bg-background-tertiary-default"><span className={cx("block h-full rounded-full", Number(c) >= 10 ? "gtm-good-dot" : "bg-accent-500")} style={{ width: `${Math.min(100, Number(c) * 10)}%` }} /></span><span className="w-6 text-end tabular-nums">{c}</span></span>} />
          ))}
        </Group>
        {many ? <p className="rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary">{t("You have 14 reviews on G2. Next: get on 2 best-of lists.")}</p> : (
          <Ask title={t("Ask 8 happy customers for a review")} line="From sarah@fernway.io, one email each. Picked from customers who renewed this year." rows={[["Subject", "Two minutes for a G2 review?"], ["To", "8 customers · Brightwell Legal, Harbor Ops +6"], ["Link", "g2.com/products/fernway/take_survey"]]} primary={{ label: t("Send 8 emails"), result: "Sent 8 from sarah@fernway.io" }} secondary={{ label: t("Edit email") }} />
        )}
      </>}
      {tab === "lists" && <Group title={t("Best-of lists")}>{F.lists.map((l) => <Row key={l.t} label={l.t} sub={t("{site} · by {author}", { site: l.site, author: l.author })} value={l.missing ? <Primary label={t("Pitch the author")} variant="secondary" onClick={() => openArtifact("pitch:writing")} /> : <Status size="sm">{t("You're listed")}</Status>} />)}</Group>}
      {tab === "launch" && <>
        <Group title={t("Product Hunt checklist")}>
          {["Hunter picked", "Gallery: 5 pictures", "First comment written", "Launch day: Tue Jan 13", "Team told to reply all day"].map((s, i) => <Row key={s} label={s}><button type="button" aria-pressed={steps[i]} onClick={() => setSteps(steps.map((x, k) => (k === i ? !x : x)))} className={cx("flex size-6 cursor-pointer items-center justify-center rounded-md ring-1 ring-inset", steps[i] ? "bg-accent-500 text-white ring-accent-500" : "ring-border-button-default")}>{steps[i] && <RiCheckLine className="size-4" aria-hidden />}</button></Row>)}
        </Group>
        <Group title={t("Awards")}><Row label={t("Legaltech Breakthrough Awards")} sub={t("Entries close Jan 30")} value={entered ? <Done onUndo={() => setEntered(false)}>{t("Entered")}</Done> : <Quiet onClick={() => setEntered(true)}>{t("Mark entered")}</Quiet>} /><Row label={t("G2 Best Software for Small Business")} sub={t("Needs 20 reviews")} value={<span className="text-body-2-regular text-text-tertiary">{t("Not yet")}</span>} /></Group>
      </>}
    </div>
  );
}

// ------------------------------------------------------------------ Coverage
export function CoverageView({ variant }: { variant?: string }) {
  const F = useView("pr.find").data?.summary;
  return F ? <CoverageViewBody variant={variant} F={F} /> : <Skeleton rows={5} />;
}
function CoverageViewBody({ variant, F }: { variant?: string; F: PrFindView["summary"] }) {
  const [shared, setShared] = useState(variant === "shared");
  const [mine, setMine] = useState<string[]>([]);
  const addMine = (u: string) => setMine((m) => [...m, u]);
  if (variant === "loading") return <><PanelTitle title={t("Coverage")} sub={t("Checking for mentions…")} /><Skeleton rows={3} /></>;
  if (variant === "empty") return <><PanelTitle title={t("Coverage")} /><Empty agent="pr" title={t("No mentions yet.")} line={t("I check every Monday at 8:00 AM.")} action={mine.length ? <Done onUndo={() => setMine([])}>{t("Added {value1} · it shows in Coverage", { value1: mine[0] })}</Done> : <AddByLink label={t("Add a mention by link")} onAdd={addMine} />} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Coverage")} sub={t("Last 30 days · checked Mon 8:00 AM")} right={<AddByLink label={t("Add by link")} onAdd={addMine} />} />
      <Group><Row label={t("Mentions")} value="2" /><Row label={t("Pitches sent")} value="14" /><Row label={t("Replies")} value="3" /><Row label={t("Named in AI answers")} sub={t("ChatGPT, Gemini · this week")} value={t("4 of 20")} /></Group>
      <Group title={t("Mentions")}>
        {F.coverage.map((c, i) => (
          <Row key={c.t} label={c.t} sub={t("{outlet} · {date} · from {pitch}", { outlet: c.outlet, date: c.date, pitch: c.pitch })}>
            {i === 0 && (shared ? <span className="text-body-2-regular text-text-secondary">{t("Drafts made")}</span> : <Primary label={t("Share it")} variant="secondary" onClick={() => { setShared(true); postMsgs([pr("Drafts made: a LinkedIn post (Sarah) and an item for issue #8. They wait for your review there.")]); }} />)}
          </Row>
        ))}
        {mine.map((u) => <Row key={u} label={u} sub={t("Added by you · read on the next check")} />)}
      </Group>
      <Group title={t("Named in AI answers this week")}>
        <Row label={t("“Best contract software for small legal teams”")} sub="ChatGPT names Fernway 3rd, citing TechCrunch Dec 4" />
        <Row label={t("“How to track contract renewals”")} sub={t("Gemini cites the Legaltech News piece")} />
      </Group>
      {shared && <Line className="px-1">{t("The LinkedIn draft waits in LinkedIn; the newsletter item waits in issue #8's plan.")}</Line>}
    </div>
  );
}
