"use client";
import { msg, t, tx } from "@/lib/i18n";
// LinkedIn's other artifacts: Trending posts, Talking points, Comments (Comment today · Replies · People you watch), How my
// posts did, Turn a talk into posts, Voice and topics, and a data tool's results table.
import { RiCheckLine, RiFileCopyLine, RiUpload2Line } from "@remixicon/react";
import { useRef, useState } from "react";
import { Loaded, Status, useFrame, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Quiet } from "@/components/agent-search/ui";
import { Done, Empty, Group, PanelTitle, Primary, Row, Skeleton, Tabs, Toggle } from "../_shared/panels";
import { Line, Warn } from "../_shared/cards";
import { postMsgs } from "../_shared/chat";
import { runFlow } from "../_shared/patterns";
import { CopyButton } from "@/components/agent-frame/ui";
import type { LinkedInCommentsView, LinkedInPointsView, LinkedInResultsView, LinkedInTalkView, LinkedInTrend, LinkedInTrendsView } from "@/contracts/linkedin";

// ------------------------------------------------------------------ Trending posts
function TrendCard({ t: localT }: { t: LinkedInTrend }) {
  const { openArtifact } = useFrame();
  const [saved, setSaved] = useState(false);
  return (
    <article className="flex break-inside-avoid flex-col gap-2.5 rounded-2xl bg-background-primary-default p-3.5 shadow-xs ring-1 ring-separator-border">
      <header className="flex items-center gap-2.5">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img src={localT.photo} alt="" className="size-9 rounded-full object-cover" />
        <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{localT.who}</span><span className="truncate text-body-2-regular text-text-tertiary">{localT.role}</span></span>
        <span className="shrink-0 text-body-2-regular text-text-tertiary">{localT.where} · {localT.age}</span>
      </header>
      <p className="text-body-regular text-text-primary">{localT.snippet}</p>
      <p className="text-body-2-regular text-text-tertiary tabular-nums" title={t("Reactions for every 1,000 followers: how far it went for its size")}>{t("{value1} per 1k followers · {value2} reactions", { value1: localT.per1k, value2: localT.reactions.toLocaleString("en-US") })}</p>
      <div className="flex flex-wrap items-center gap-1">
        <Primary label={t("Write my version")} variant="secondary" onClick={() => openArtifact("post:writing")} />
        <Quiet onClick={() => setSaved(!saved)}>{saved ? t("Saved to swipe files") : t("Save to swipe files")}</Quiet>
      </div>
    </article>
  );
}

export function TrendingView({ variant }: { variant?: string }) {
  return <Loaded q={useView("linkedin.trends")}>{(d) => <TrendingBody variant={variant} d={d} />}</Loaded>;
}
function TrendingBody({ variant, d }: { variant?: string; d: LinkedInTrendsView }) {
  const { state, openArtifact } = useFrame();
  const [all, setAll] = useState(false);
  const [topic, setTopic] = useState<string>(msg("All topics"));
  const [src, setSrc] = useState("both");
  if (variant === "loading") return <><PanelTitle title={t("Trending posts")} sub={t("Reading LinkedIn (last week) and X (last 2 days)…")} /><Skeleton rows={5} /></>;
  if (variant === "topics") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Trending posts")} sub={t("No topics yet. Pick up to 5.")} />
      <div className="flex flex-wrap gap-2 px-1">{["contract AI", "CLM", "legal ops", "procurement"].map((localT, i) => <button key={localT} type="button" aria-pressed={i === 0} className={cx("flex min-h-11 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium ring-1 ring-inset lg:min-h-9", i === 0 ? "bg-accent-500/12 text-accent-600 ring-accent-500" : "bg-background-primary-default text-text-primary ring-border-button-default")}>{i === 0 && <RiCheckLine className="size-4" aria-hidden />}{localT}</button>)}<button type="button" className="min-h-11 rounded-full px-3 text-body-medium text-accent-600 lg:min-h-9">{t("+ Add")}</button></div>
      <Line className="px-1">{t("Suggested from fernway.io and your keyword plan.")}</Line>
      <div className="px-1"><Primary label={t("Read trending posts")} price="$0.003 a topic" onClick={() => openArtifact("trending")} /></div>
    </div>
  );
  let list = d.rows.filter((localT) => (topic === "All topics" || localT.topic === topic) && (src === "both" || localT.where === src));
  if (variant === "few") list = list.slice(0, 2);
  const big = state.expanded;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Trending posts")} sub={t("Read Dec 6, 9:12 AM · 42 posts · sorted by went furthest")} right={<Primary label={t("Talking points")} variant="secondary" onClick={() => openArtifact("points")} />} />
      {variant === "source-down" && <Warn>{t("LinkedIn posts didn't load (the search tool timed out). X posts are here.")}<b className="font-medium">{t("Try LinkedIn again · $0.003")}</b></Warn>}
      {variant === "few" && <Warn>{t("Only 2 posts this week on “clause library”. Try a wider topic.")}</Warn>}
      <Tabs items={[["All topics", "All topics"], ["contract AI", "contract AI"], ["CLM", "CLM"], ["legal ops", "legal ops"], ["procurement", "procurement"]]} value={topic} onChange={setTopic} />
      <Tabs items={[["both", "LinkedIn and X"], ["LinkedIn", "On LinkedIn · last week"], ["X", "On X · last 2 days"]]} value={src} onChange={setSrc} />
      <div className={cx(big ? "columns-1 gap-3 @2xl:columns-2 @4xl:columns-3 [&>*]:mb-3" : "flex flex-col gap-3")}>
        {(variant === "source-down" ? list.filter((localT) => localT.where === "X") : list).map((localT) => <TrendCard key={localT.id} t={localT} />)}
      </div>
      {variant === "huge" && (all ? <Line className="px-1">{t("That's every post read this week.")}</Line> : <div className="px-1"><Primary label={t("Show 30 more")} variant="secondary" onClick={() => setAll(true)} /></div>)}
    </div>
  );
}

export function PointsView({ variant }: { variant?: string }) {
  return <Loaded q={useView("linkedin.points")}>{(d) => <PointsBody variant={variant} d={d} />}</Loaded>;
}
function PointsBody({ variant, d }: { variant?: string; d: LinkedInPointsView }) {
  const { openArtifact, openSettings } = useFrame();
  if (variant === "noai") return <><PanelTitle title={t("Talking points")} sub={t("contract AI")} /><Empty agent="linkedin" title={t("Connect your AI to get talking points")} line={t("Trending posts are still listed. Your AI turns them into points in your voice.")} action={<Primary label={t("Connect Claude")} onClick={() => openSettings("ai")} />} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Talking points")} sub={t("contract AI · from 42 posts · your AI (Claude)")} />
      <Group>
        {d.rows.map((p) => (
          <Row key={p.text} label={p.text} sub={p.xOnly ? t("On X, not yet on LinkedIn") : undefined}>
            <Primary label={t("Write the post")} variant="secondary" onClick={() => openArtifact("post:writing")} />
          </Row>
        ))}
      </Group>
    </div>
  );
}

// ------------------------------------------------------------------ Comments
export function CommentsView({ variant }: { variant?: string }) {
  return <Loaded q={useView("linkedin.comments")}>{(d) => <CommentsBody variant={variant} d={d} />}</Loaded>;
}
function CommentsBody({ variant, d }: { variant?: string; d: LinkedInCommentsView }) {
  const picks = d.rows.flatMap((r) => (r.kind === "pick" ? [r] : [])), replies = d.rows.flatMap((r) => (r.kind === "reply" ? [r] : []));
  const [tab, setTab] = useState(variant === "replies" ? t("Replies") : variant === "watch" ? t("People you watch") : t("Comment today"));
  const { openArtifact } = useFrame();
  const [done, setDone] = useState<Record<string, "done" | "skip">>(variant === "done" ? { c1: "done", c2: "done", c3: "skip", c4: "done" } : {});
  const [text, setText] = useState<Record<string, string>>({});
  const [watch, setWatch] = useState<[string, string, string][]>([["Nina Raman", "GC at a Series C fintech", "Posted today"], ["Tom Becker", "Legal ops lead", "Posted 2 days ago"], ["Jen Walsh", "Procurement director", "Posted today"], ["Chris Taylor", "CLM consultant", "Quiet this week"], ["Lauren Price", "Deputy GC", "Posted yesterday"], ["David Morales", "COO at a 200-person agency", "Quiet this week"]]);
  const [adding, setAdding] = useState<string | null>(null);
  // Copy the draft (as edited), open LinkedIn in a new tab; the person posts it there themselves.
  const copyOpen = (id: string, draft: string) => { void navigator.clipboard?.writeText(text[id] ?? draft).catch(() => {}); window.open("https://www.linkedin.com/feed/", "_blank", "noopener"); setDone((d) => ({ ...d, [id]: "done" })); };
  const addPerson = () => { const n = adding?.trim(); if (n) setWatch((w) => [...w, [n, "Added by you", "First check tomorrow"]]); setAdding(null); };
  if (variant === "empty") return <><PanelTitle title={t("Comments")} /><Empty agent="linkedin" title={t("Read trending posts first")} line={t("So I can pick posts worth a comment today.")} action={<Primary label={t("Read trending posts")} price="$0.003" onClick={() => openArtifact("trending")} />} /></>;
  if (variant === "loading") return <><PanelTitle title={t("Comments")} sub={t("Picking today's posts…")} /><Skeleton rows={4} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Comments")} sub={variant === "done" ? t("Done for today: 3 commented, 1 skipped.") : t("Today · 8 posts worth a comment · you post them yourself")} />
      <Tabs items={[["Comment today", "Comment today · 8"], ["Replies", "Replies · 2"], ["People you watch", "People you watch · 6"]]} value={tab} onChange={setTab} />
      {variant === "ai-failed" && <Warn>{t("Comments didn't draft.")}<b className="font-medium">{t("Pick again")}</b></Warn>}
      {tab === "Comment today" && picks.map((p) => (
        <div key={p.id} className={cx("flex flex-col gap-2.5 rounded-2xl bg-background-secondary-default p-3.5", done[p.id] && "opacity-60")}>
          <header className="flex items-center gap-2.5">
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img src={p.photo} alt="" className="size-8 rounded-full object-cover" />
            <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{p.who}</span><span className="truncate text-body-2-regular text-text-tertiary">{p.why}</span></span>
          </header>
          <p className="text-body-2-regular text-text-secondary">“{p.snippet}”</p>
          <textarea aria-label={t("Comment for {value1}", { value1: p.who })} value={text[p.id] ?? p.draft} onChange={(e) => setText({ ...text, [p.id]: e.target.value })} rows={3} className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
          {done[p.id] ? <Done onUndo={() => setDone((d) => { const n = { ...d }; delete n[p.id]; return n; })}>{done[p.id] === "done" ? t("Commented") : t("Skipped")}</Done> : (
            <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
              <Primary label={t("Copy and open LinkedIn")} variant="secondary" onClick={() => copyOpen(p.id, p.draft)} />
              <Quiet onClick={() => setDone({ ...done, [p.id]: "skip" })}>{t("Skip")}</Quiet>
            </div>
          )}
        </div>
      ))}
      {tab === "Replies" && replies.map((r) => (
        <div key={r.id} className="flex flex-col gap-2.5 rounded-2xl bg-background-secondary-default p-3.5">
          <header className="flex items-center gap-2.5">
            {/* eslint-disable-next-line @next/next/no-img-element */}
            <img src={r.photo} alt="" className="size-8 rounded-full object-cover" />
            <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-medium text-text-primary">{r.who}</span><span className="truncate text-body-2-regular text-text-tertiary">{t("On “{value1}”", { value1: r.on })}</span></span>
          </header>
          <p className="text-body-regular text-text-primary">{r.text}</p>
          <textarea aria-label={t("Reply to {value1}", { value1: r.who })} value={text[r.id] ?? r.draft} onChange={(e) => setText({ ...text, [r.id]: e.target.value })} rows={2} className="w-full resize-none rounded-xl bg-background-primary-default px-3 py-2 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
          {done[r.id] ? <Done onUndo={() => setDone((d) => { const n = { ...d }; delete n[r.id]; return n; })}>{done[r.id] === "done" ? t("Replied") : t("Skipped")}</Done>
            : <div className="flex gap-2"><Primary label={t("Copy and open LinkedIn")} variant="secondary" onClick={() => copyOpen(r.id, r.draft)} /><Quiet onClick={() => setDone({ ...done, [r.id]: "skip" })}>{t("Skip")}</Quiet></div>}
        </div>
      ))}
      {tab === "People you watch" && (
        <>
          {variant === "watch-wallet" && <Warn>{t("Not enough in your wallet · watching paused.")}<b className="font-medium">{t("Add money")}</b></Warn>}
          <Group title={t("Checked every day · $0.002 a profile a check")} action={<Primary label={t("Add a person")} variant="ghost" onClick={() => setAdding("")} />}>
            {watch.map(([n, r, s]) => <Row key={n} label={n} sub={r} value={<span className="text-body-2-regular text-text-tertiary">{s}</span>} />)}
            {adding !== null && (
              <form className="flex items-center gap-2 py-2 pe-3" onSubmit={(e) => { e.preventDefault(); addPerson(); }}>
                <input aria-label={t("Name or LinkedIn link")} autoFocus placeholder={t("Name or LinkedIn link")} value={adding} onChange={(e) => setAdding(e.target.value)} className="h-11 min-w-0 flex-1 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-9" />
                <Primary label={t("Add")} variant="secondary" onClick={addPerson} />
                <Primary label={t("Cancel")} variant="ghost" onClick={() => setAdding(null)} />
              </form>
            )}
          </Group>
          <p className="px-1 text-body-2-regular text-text-tertiary">{t("{value1} of 20 · $0.36 a month", { value1: watch.length })}</p>
        </>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ How my posts did
function Chart({ values, weeks, label, tone = "#155dfc" }: { values: number[]; weeks: string[]; label: string; tone?: string }) {
  const max = Math.max(...values), min = Math.min(...values) * 0.9;
  const pts = values.map((v, i) => `${(i / (values.length - 1)) * 100},${38 - ((v - min) / (max - min)) * 34}`).join(" ");
  return (
    <figure className="flex flex-col gap-1">
      <svg viewBox="0 0 100 40" preserveAspectRatio="none" className="h-32 w-full" role="img" aria-label={tx(label)}>
        {[10, 20, 30].map((y) => <line key={y} x1="0" x2="100" y1={y} y2={y} stroke="currentColor" className="text-separator-border" strokeWidth="0.3" vectorEffect="non-scaling-stroke" />)}
        <polyline points={`0,40 ${pts} 100,40`} fill={tone} fillOpacity="0.08" stroke="none" />
        <polyline points={pts} fill="none" stroke={tone} strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinejoin="round" strokeLinecap="round" />
      </svg>
      <figcaption className="flex justify-between text-caption-1-regular text-text-tertiary"><span>{weeks[0]}</span><span>{weeks.at(-1)}</span></figcaption>
    </figure>
  );
}

export function ResultsView({ variant }: { variant?: string }) {
  return <Loaded q={useView("linkedin.results")}>{(d) => <ResultsBody variant={variant} d={d} />}</Loaded>;
}
function ResultsBody({ variant, d }: { variant?: string; d: LinkedInResultsView }) {
  const { state, openArtifact } = useFrame();
  const s = d.summary;
  const [sort, setSort] = useState<"impressions" | "reactions" | "comments" | "clicks">("impressions");
  if (variant === "loading") return <><PanelTitle title={t("How my posts did")} /><div className="h-40 animate-pulse rounded-2xl bg-background-secondary-default motion-reduce:animate-none" /><Skeleton rows={3} /></>;
  if (variant === "empty") return <><PanelTitle title={t("How my posts did")} /><Empty agent="linkedin" title={t("No posts yet")} action={<Primary label={t("Plan my week")} onClick={runFlow("linkedin", "plan")} />} /></>;
  if (variant === "failed") return <><PanelTitle title={t("How my posts did")} /><Warn>{t("Stats didn't load from LinkedIn.")}<b className="font-medium">{t("Try again")}</b></Warn></>;
  const posts = [...d.rows].sort((a, b) => b[sort] - a[sort]);
  if (variant === "unavailable") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("How my posts did")} sub={t("Last 12 weeks · 24 posts")} />
      <p className="rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary">{t("Post numbers need LinkedIn's permission we're still waiting on. Your posts and links are below; numbers show here once LinkedIn shares them.")}</p>
      <Group title={t("Posts")}>{d.rows.map((p) => <Row key={p.t} label={p.t} sub={p.d} />)}</Group>
      <ConsistencyGrid weeks={s.weeks} />
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("How my posts did")} sub={t("Last 12 weeks · Sarah · from LinkedIn")} right={<Primary label={t("Review my last 8 weeks")} variant="secondary" onClick={runFlow("linkedin", "review")} />} />
      <Group>
        <Row label={t("Impressions")} sub={t("Last 7 days")} value={s.impressionsNow.toLocaleString("en-US")} />
        <Row label={t("Followers")} sub={t("+{value1} this week", { value1: s.followersNew })} value={s.followersNow.toLocaleString("en-US")} />
        <Row label={t("Profile views")} sub={t("Last 7 days")} value={s.profileViews.toLocaleString("en-US")} />
      </Group>
      <div className="rounded-2xl bg-background-secondary-default p-3"><p className="pb-1 text-body-2-medium text-text-secondary">{t("Impressions a week")}</p><Chart values={s.impressions} weeks={s.weeks} label={t("Impressions a week, last 12 weeks")} /></div>
      <div className="flex items-start gap-3 rounded-2xl bg-background-secondary-default p-3.5">
        <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("Worth posting again")}</span><span className="text-body-2-regular text-text-secondary">{t("Your Nov 18 carousel did 3× your average.")}</span></span>
        <Primary label={t("Post a new version")} variant="secondary" onClick={() => openArtifact("post:carousel")} />
      </div>
      <Group title={t("Posts")} action={<Tabs items={[["impressions", "Impressions"], ["reactions", "Reactions"], ["comments", "Comments"], ["clicks", "Clicks"]]} value={sort} onChange={(v) => setSort(v as typeof sort)} />}>
        {(state.expanded ? posts : posts.slice(0, 5)).map((p) => (
          <Row key={p.t} label={p.t} sub={p.d} value={<span className="flex gap-4 tabular-nums"><span className="w-14 text-end">{p.impressions.toLocaleString("en-US")}</span><span className="hidden w-10 text-end text-text-secondary sm:inline">{p.reactions}</span><span className="hidden w-8 text-end text-text-secondary sm:inline">{p.comments}</span></span>} />
        ))}
      </Group>
      <ConsistencyGrid weeks={s.weeks} />
    </div>
  );
}

function ConsistencyGrid({ weeks: labels }: { weeks: string[] }) {
  const weeks = [2, 2, 1, 3, 2, 2, 0, 3, 2, 2, 3, 3];
  return (
    <Group title={t("Posting, last 12 weeks")}>
      <div className="flex items-end gap-1.5 py-3 pe-3">
        {weeks.map((n, i) => <span key={i} className="flex flex-1 flex-col-reverse gap-1" title={t("{value1}: {n} posts", { value1: labels[i], n })}>{[0, 1, 2].map((k) => <span key={k} className={cx("h-3 rounded-sm", k < n ? "bg-accent-500" : "bg-background-tertiary-default")} />)}</span>)}
      </div>
    </Group>
  );
}

// ------------------------------------------------------------------ Turn a talk into posts
export function TalkView() {
  return <Loaded q={useView("linkedin.talk")}>{(d) => <TalkBody d={d} />}</Loaded>;
}
function TalkBody({ d }: { d: LinkedInTalkView }) {
  const [on, setOn] = useState(d.rows.map((p) => p.on));
  const [file, setFile] = useState("Renewals without surprises.vtt · 48 min");
  const pick = useRef<HTMLInputElement>(null);
  const n = on.filter(Boolean).length;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Turn a talk into posts")} sub={t("Webinar · Renewals without surprises.vtt · 48 min · your AI found 7 posts")} right={<Primary label={t("Add {n} posts to drafts", { n })} onClick={() => postMsgs([{ from: "linkedin", say: t("Added {n} posts to drafts, in the next free slots from Tue Dec 15. Each one waits for your approval.", { n }) }])} />} />
      <div className="flex items-center gap-2 rounded-xl bg-background-secondary-default px-3 py-2.5 text-body-2-regular text-text-secondary"><RiUpload2Line className="size-4" aria-hidden />{file}<Quiet className="ms-auto" onClick={() => pick.current?.click()}>{t("Replace")}</Quiet>
        <input ref={pick} type="file" accept=".txt,.vtt,.srt" className="hidden" aria-label={t("Pick a transcript")} onChange={(e) => { const f = e.target.files?.[0]; if (f) setFile(`${f.name} · your AI reads it next`); }} /></div>
      <Group>
        {d.rows.map((p, i) => (
          <Row key={p.t} label={p.t} sub={i === 6 ? t("Names a price: check before it goes out") : t("As Sarah · text post")}>
            <Toggle label={p.t} on={on[i]!} onChange={(v) => setOn(on.map((x, j) => (j === i ? v : x)))} />
          </Row>
        ))}
      </Group>
      <p className="px-1 text-body-2-regular text-text-tertiary">{t("Release notes too? I can also add a section to the next newsletter.")}</p>
    </div>
  );
}

// ------------------------------------------------------------------ Voice and topics (setup)
export function VoiceView({ variant }: { variant?: string }) {
  const [ok, setOk] = useState(false);
  const { openSettings } = useFrame();
  if (variant === "reading") return <><PanelTitle title={t("Voice and topics")} sub={t("Reading fernway.io…")} /><Skeleton rows={4} /></>;
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Voice and topics")} sub={t("From fernway.io and Company › Brand & voice · per person")} right={ok ? <Done onUndo={() => setOk(false)}>{t("Confirmed")}</Done> : <Primary label={t("Looks right")} onClick={() => setOk(true)} />} />
      <Group title="Sarah Kim">
        <Row label={t("About you")} sub={t("Head of Marketing at Fernway. Ran legal ops at a 300-person company before moving to marketing.")} />
        <Row label={t("Who you write for")} sub={t("Legal and ops leads at US companies with 50–500 people (from your ICPs)")} />
        <Row label={t("How you sound")} sub={t("Plain, calm, practical. Short lines. Numbers over adjectives. No hype words.")} />
      </Group>
      <Group title={t("Themes")}>
        <div className="flex flex-wrap gap-1.5 py-3 pe-3">{["Contract renewals", "Clause libraries", "SOC 2 and audits", "Legal ops habits", "Building Fernway", "Customer stories"].map((localT) => <span key={localT} className="rounded-full bg-background-primary-default px-3 py-1.5 text-body-2-medium text-text-primary ring-1 ring-separator-border">{localT}</span>)}<button type="button" className="rounded-full px-3 py-1.5 text-body-2-medium text-accent-600">{t("+ Add theme")}</button></div>
      </Group>
      <Group><Row label={t("Company tone")} sub={t("Shared with Newsletter and Creatives")} value={<Quiet onClick={() => openSettings("company-brand")}>{t("Edit in Company › Brand")}</Quiet>} /></Group>
    </div>
  );
}

// ------------------------------------------------------------------ data tool results
export function ToolView({ variant }: { variant?: string }) {
  return <Loaded q={useView("linkedin.trends")}>{(d) => <ToolBody variant={variant} d={d} />}</Loaded>;
}
function ToolBody({ variant, d }: { variant?: string; d: LinkedInTrendsView }) {
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("LinkedIn post search")} sub={t("“clause libraries” · last 30 days · 18 posts · $0.003")} right={<CopyButton label={t("Copy all")} variant="secondary" text={d.rows.slice(0, 6).map((localT) => `${localT.who} · ${localT.age} ago · ${localT.reactions} reactions\n${localT.snippet}`).join("\n\n")} />} />
      {variant === "backup" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Tried the first search: failed ($0.00) · used the backup: $0.004")}</p>}
      <Group>
        {d.rows.slice(0, 6).map((localT) => <Row key={localT.id} label={localT.snippet.slice(0, 70) + "…"} sub={t("{value1} · {value2} ago", { value1: localT.who, value2: localT.age })} value={<span className="tabular-nums">{localT.reactions.toLocaleString("en-US")}</span>} />)}
      </Group>
      <p className="flex items-center gap-1.5 px-1 text-body-2-regular text-text-tertiary"><RiFileCopyLine className="size-4" aria-hidden />{t("Past runs are in Work › Done")}</p>
      <Status size="sm">{t("Free to re-open · runs again for $0.003")}</Status>
    </div>
  );
}
