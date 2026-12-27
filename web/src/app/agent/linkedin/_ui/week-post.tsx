"use client";
import { msg, t, tx } from "@/lib/i18n";
// LinkedIn's Week (calendar) and Post (LinkedIn's own preview + Post settings) artifacts. Variants come from the artifact
// id ("week:huge", "post:tofix"), so every state has an address.
import { RiAddLine, RiArrowGoBackLine, RiComputerLine, RiLoader4Line, RiSmartphoneLine } from "@remixicon/react";
import { useState } from "react";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { Loaded, runAction, Status, useFrame, useThing, useView } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { AutoTextarea, Quiet } from "@/components/agent-search/ui";
import { Done, Group, PanelTitle, Primary, Row, Skeleton, Tabs, Toggle } from "../_shared/panels";
import { Line, Warn } from "../_shared/cards";
import { useWide } from "../_shared/wide";
import { runFlow } from "../_shared/patterns";
import { CopyButton } from "@/components/agent-frame/ui";
import { dayKey, mondayOf, PostCalendar } from "./calendar";
import { LinkedInPost, POSTERS, PostCarousel, PostPoll, Slide, Ad, useSamples } from "../_shared/visuals";
import type { LinkedInWeekPost as WeekPost, LinkedInWeekView, LinkedInWho as Who } from "@/contracts/linkedin";

const avatar = (w: Who) => (w === "page" ? null : POSTERS[w].photo);

function PostChip({ p, onOpen }: { p: WeekPost; onOpen: () => void }) {
  const a = avatar(p.who);
  return (
    <button type="button" onClick={onOpen} title={t("{value1} · why: {value2}", { value1: p.title, value2: p.why })} className="group flex w-full min-w-0 cursor-pointer flex-col gap-1.5 rounded-xl bg-background-primary-default p-2.5 text-start shadow-xs ring-1 ring-separator-border transition-shadow hover:shadow-md">
      <span className="flex min-w-0 items-center gap-1.5 text-body-2-regular text-text-tertiary">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        {a ? <img src={a} alt="" className="size-5 shrink-0 rounded-full object-cover" /> : <span className="flex size-5 shrink-0 items-center justify-center rounded bg-[#1e2a5a] text-[10px] font-bold text-white">{t("F")}</span>}
        <span className="truncate">{p.whoName}</span>
      </span>
      <span className="line-clamp-3 text-body-2-medium text-text-primary">{p.title}</span>
      <span className="text-caption-1-regular text-text-tertiary tabular-nums">{p.time} · {tx(p.format)}</span>
      <Status size="sm" className="self-start">{tx(p.status)}</Status>
    </button>
  );
}

const FILTERS: [string, string][] = [["all", msg("Everyone")], ["sarah", "Sarah"], ["marcus", "Marcus"], ["page", "Fernway page"]];

/** The week: a day list in the panel (and on phones), a 14-day calendar with a Drafts lane at full width. */
export function WeekView({ variant }: { variant?: string }) {
  return <Loaded q={useView("linkedin.week")}>{(d) => <WeekBody variant={variant} d={d} />}</Loaded>;
}
function WeekBody({ variant, d }: { variant?: string; d: LinkedInWeekView }) {
  const DAYS = d.summary.days;
  const { state, openArtifact } = useFrame();
  const wide = useWide();
  const [who, setWho] = useState("all");
  const [ok, setOk] = useState(variant === "approved");
  const big = state.expanded && wide;
  if (variant === "loading") return <><PanelTitle title={t("Next week")} sub={t("Dec 7 – 13")} /><div className="grid grid-cols-7 gap-2">{DAYS.slice(0, 7).map(([d]) => <div key={d} className="flex flex-col gap-2"><span className="text-body-2-regular text-text-tertiary">{d}</span><span className="h-24 animate-pulse rounded-xl bg-background-secondary-default motion-reduce:animate-none" /></div>)}</div></>;
  let posts = d.rows.filter((p) => who === "all" || p.who === who);
  if (variant === "failed-one") posts = posts.map((p) => (p.id === "p3" ? { ...p, status: "Didn't write" as const } : p.id === "p1" ? { ...p, status: "To approve" as const } : p));
  if (variant === "written") posts = posts.map((p) => (["p1", "p3", "p5"].includes(p.id) ? { ...p, status: "To approve" as const } : p));
  if (variant === "approved") posts = posts.map((p) => (["p1", "p2", "p3", "p5"].includes(p.id) ? { ...p, status: "Scheduled" as const } : p));
  if (variant === "empty") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Next week")} sub={t("Dec 7 – 13")} />
      <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-10 text-center">
        <p className="text-headline-medium text-text-primary">{t("You have no posting days yet.")}</p>
        <Line>{t("Pick days and I'll plan posts into them.")}</Line>
        <Primary label={t("Use Tue and Thu 8:30 AM")} onClick={() => openArtifact("week")} />
      </div>
    </div>
  );
  const days = big ? DAYS : DAYS.slice(0, 7);
  const huge = variant === "huge";
  const open = (p: WeekPost) => openArtifact(p.who === "page" ? "post:page" : p.format === "Poll" ? "post:poll" : p.format === "Carousel" ? "post:carousel" : p.who === "marcus" ? "post:marcus" : p.status === "Held" ? "post:held" : "post");
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={big ? t("Dec 7 – 20") : t("Next week")} sub={big ? t("Drag a post to another day · times are New York") : t("Dec 7 – 13 · times are New York")} right={ok ? <Done onUndo={() => setOk(false)}>{t("Plan approved · your AI is writing")}</Done> : <Primary label={t("Approve the plan")} variant="secondary" onClick={() => setOk(true)} />} />
      <Tabs items={FILTERS} value={who} onChange={setWho} />
      {big ? (
        <div className="flex min-w-0 gap-3">
          <div className="grid min-w-0 flex-1 grid-cols-7 gap-2">
            {days.map(([d, date], i) => {
              const list = posts.filter((p) => p.date === date);
              const extra = huge && i % 3 === 1 ? 4 : 0;
              return (
                <div key={date} className={cx("flex min-h-36 min-w-0 flex-col gap-2 rounded-2xl p-2", i === 0 ? "bg-accent-500/6" : "bg-background-secondary-default")}>
                  <span className="flex items-baseline justify-between px-1 text-body-2-medium text-text-secondary"><span>{d}</span><span className="text-text-tertiary tabular-nums">{date.replace("Dec ", "")}</span></span>
                  {list.slice(0, huge ? 2 : 4).map((p) => <PostChip key={p.id} p={p} onOpen={() => open(p)} />)}
                  {extra > 0 && <button type="button" className="cursor-pointer rounded-lg py-1 text-body-2-medium text-accent-600 hover:underline">{t("+{extra} more", { extra })}</button>}
                  {!list.length && d !== "Sat" && d !== "Sun" && <button type="button" className="flex min-h-11 cursor-pointer items-center justify-center gap-1 rounded-xl text-body-2-regular text-text-tertiary hover:bg-background-tertiary-default"><RiAddLine className="size-4" aria-hidden />{t("Add post")}</button>}
                </div>
              );
            })}
          </div>
          <aside className="flex w-56 shrink-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-2">
            <span className="px-1 text-body-2-medium text-text-secondary">{t("Drafts")}<span className="text-text-tertiary">3</span></span>
            {["Year in review: 4 things we got wrong", "What a good DPA inventory looks like", "The 90-day renewal list"].map((localT) => <div key={localT} className="rounded-xl bg-background-primary-default p-2.5 text-body-2-medium text-text-primary shadow-xs ring-1 ring-separator-border">{localT}<span className="mt-1 block text-caption-1-regular text-text-tertiary">{t("No day yet")}</span></div>)}
          </aside>
        </div>
      ) : (
        // The panel's one week as a calendar too.
        <PostCalendar compact start={mondayOf(new Date("Dec 7, 2026"))} days={7} onOpen={(id) => { const p = posts.find((x) => x.id === id); if (p) open(p); }}
          posts={posts.map((p) => ({ id: p.id, day: dayKey(new Date(`${p.date}, 2026`)), time: p.time, title: p.title, who: p.whoName, photo: avatar(p.who), page: p.who === "page", format: p.format, status: p.status, why: p.why }))} />
      )}
    </div>
  );
}

/** `week`: the post in the week's plan (linkedin.week) that this preview approves. */
type PV = { textId: string; week?: string; who: "sarah" | "marcus" | "page"; when: string; format: string; media?: "picture" | "carousel" | "poll"; status: string; at: number };
const POSTS: Record<string, PV> = {
  default: { textId: "soc2", week: "p2", who: "sarah", when: "Wed Dec 9, 8:30 AM", format: t("Picture"), media: "picture", status: "To approve", at: 3 },
  carousel: { textId: "carousel", week: "p1", who: "sarah", when: "Tue Dec 8, 8:30 AM", format: t("Carousel"), media: "carousel", status: "To approve", at: 3 },
  marcus: { textId: "marcus", week: "p4", who: "marcus", when: "Thu Dec 10, 10:00 AM", format: t("Text"), status: "To approve", at: 3 },
  poll: { textId: "poll", week: "p5", who: "marcus", when: "Thu Dec 10, 1:00 PM", format: t("Poll"), media: "poll", status: "You post this", at: 3 },
  page: { textId: "page", week: "p6", who: "page", when: "Fri Dec 11, 9:00 AM", format: t("Picture"), media: "picture", status: "You post this", at: 3 },
};
const STEPS = [msg("Idea"), msg("Your AI writes"), msg("Checks"), msg("You approve"), msg("Posted")];

/** One post: LinkedIn's own preview (phone / desktop), quick edits, and Post settings as calm rows. */
export function PostView({ variant = "ready" }: { variant?: string }) {
  const base = POSTS[variant] ?? POSTS.default!;
  const id = variant === "tofix" || variant === "blocked" ? "soc2-tofix" : base.textId;
  return <Loaded q={useThing("linkedin.post", id)}>{(d) => <PostBody variant={variant} base={base} id={id} initial={d.summary.text} />}</Loaded>;
}
function PostBody({ variant, base, id, initial }: { variant: string; base: PV; id: string; initial: string }) {
  const samples = useSamples();
  const DEMO_ADS = samples.ads;
  const [device, setDevice] = useState<"desktop" | "phone">("desktop");
  const [text, setText] = useState(initial);
  const [editing, setEditing] = useState(variant === "edit");
  const [aiChanged, setAiChanged] = useState(variant === "edited");
  const [tab, setTab] = useState(variant === "tofix" ? "checks" : "settings");
  const [approved, setApproved] = useState(variant === "scheduled");
  const { openArtifact } = useFrame();
  const [fixed, setFixed] = useState<Record<string, string>>({});
  const [undone, setUndone] = useState(false);
  const who = POSTERS[base.who];
  const media = base.media === "carousel" ? <PostCarousel /> : base.media === "poll" ? <PostPoll q="How far ahead do you review renewals?" options={["30 days", "60 days", "90 days", "When the invoice lands"]} /> : base.media === "picture" ? <div className="bg-[#f3f2ef] p-0"><Ad ad={variant === "page" ? DEMO_ADS[1]! : DEMO_ADS[0]!} ratio="1:1" className="!rounded-none" /></div> : undefined;
  const writing = variant === "writing" || variant === "silent";
  const toFix = variant === "tofix" || variant === "blocked" ? 2 - Object.keys(fixed).length : 0;
  const fix = (k: string, what: string) => setFixed({ ...fixed, [k]: what });
  const unfix = (k: string) => setFixed((f) => { const n = { ...f }; delete n[k]; return n; });

  if (variant === "empty") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("New post")} sub={t("As Sarah · next free slot Tue Dec 15, 8:30 AM")} />
      <div className="rounded-2xl bg-background-primary-default p-4 ring-1 ring-separator-border">
        <AutoTextarea aria-label={t("Post text")} placeholder={t("Start typing, or tell me what it's about.")} className="min-h-40 w-full resize-none bg-transparent text-body-regular text-text-primary outline-none placeholder:text-text-tertiary" />
      </div>
      <Group title={t("Start from")}><Row label={t("An idea from the plan")} /><Row label={t("A page on fernway.io")} /><Row label={t("A trending post")} /><Row label={t("A talk or a transcript")} sub={t(".txt, .vtt or .srt, up to about 60 minutes")} /><Row label={t("Release notes")} /></Group>
    </div>
  );
  if (variant === "loading") return <><PanelTitle title={t("Opening the post…")} /><Skeleton rows={4} /></>;

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-start gap-3 px-1">
        <div className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
          <h2 className="text-body-medium text-text-primary">{base.status === "You post this" ? t("You post this one") : variant === "posted" ? t("Posted") : t("Post")}</h2>
          <p className="text-body-2-regular text-text-tertiary">{variant === "posted" ? t("Tue Dec 1, 8:31 AM · as Sarah · See it on LinkedIn") : t("{value1} · as {value2}{value3}", { value1: base.when, value2: who.name.split(" ")[0], value3: base.status === "You post this" && variant === "page" ? " · Fernway page" : "" })}</p>
        </div>
        {base.status === "You post this" ? <CopyButton label={t("Copy text")} variant="primary" text={text} /> : variant === "posted" ? <span className="flex flex-wrap items-center gap-2"><Primary label={t("Turn engagers into a list")} variant="secondary" onClick={() => window.dispatchEvent(new CustomEvent("agent-frame:go", { detail: "library:li-engagers-soc2" }))} /><Primary label={t("See it on LinkedIn")} variant="ghost" href="https://www.linkedin.com" /></span> : approved ? <Done onUndo={() => setApproved(false)}>{t("Scheduled · {value1}", { value1: base.when })}</Done>
            : <Primary label={t("Approve and schedule")} price={t("Posts {value1}", { value1: base.when.replace(/^(\w+) \w+ \d+, /, "$1 ") })} disabled={writing || toFix > 0 || variant === "held"} title={toFix ? t("Fix {value1} first", { value1: toFix === 1 ? "1 thing" : `${toFix} things` }) : writing ? t("Your AI is still writing") : undefined} onClick={() => { setApproved(true); if (base.week) void runAction("linkedin.approvePost", { id: base.week }); }} />}
      </div>
      <StepBar at={variant === "posted" ? 4 : writing ? 1 : base.at} />
      {variant === "held" && <Warn>{t("Held: LinkedIn signed you out on Dec 4. It goes out by itself when you reconnect.")}</Warn>}
      {variant === "failed" && <Warn>{t("Couldn't post: LinkedIn said the picture is too large (over 5 MB).")}<b className="font-medium">{t("Post again")}</b></Warn>}
      {variant === "missed" && <Warn>{t("This post missed its time (Tue 8:30 AM). Pick a new time.")}</Warn>}
      {variant === "waiting" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("Waiting for Marcus's edits since 2:10 PM")}</p>}
      {base.status === "You post this" && <p className="rounded-xl bg-background-secondary-default px-3 py-2 text-body-2-regular text-text-secondary">{t("LinkedIn doesn't let apps post")}{variant === "page" ? t("on company pages") : t("polls")}{t(". Copy the text, post it, then tell me:")}<b className="font-medium text-text-primary">{t("I posted it")}</b>.</p>}
      {aiChanged && <div className="flex items-center gap-2 rounded-xl bg-accent-500/8 px-3 py-2 text-body-2-regular text-accent-600"><RiArrowGoBackLine className="size-4" aria-hidden />{t("Your AI made it shorter and ended on the demo link.")}<Quiet className="ms-auto" onClick={() => setAiChanged(false)}>{t("Undo")}</Quiet></div>}

      <div className="flex items-center justify-between gap-2 px-1">
        <SegmentedControl aria-label={t("Preview")} selectedKeys={new Set([device])} onSelectionChange={(k) => setDevice(String([...k][0] ?? "desktop") as "desktop" | "phone")}>
          <SegmentedControlItem id="desktop"><RiComputerLine className="size-4" aria-hidden />{t("Desktop")}</SegmentedControlItem>
          <SegmentedControlItem id="phone"><RiSmartphoneLine className="size-4" aria-hidden />{t("Phone")}</SegmentedControlItem>
        </SegmentedControl>
        <span className="text-body-2-regular text-text-tertiary tabular-nums">{writing ? "" : t("{value1} characters · Saved", { value1: text.length })}</span>
      </div>

      {writing ? (
        <div className="flex flex-col items-center gap-3 rounded-2xl bg-background-secondary-default px-6 py-12 text-center">
          {variant === "silent" ? <>
            <p className="text-headline-medium text-text-primary">{t("Your AI didn't answer.")}</p>
            <Line>{t("Nothing was lost. Your notes are kept.")}</Line>
            <Primary label={t("Write it again")} onClick={() => openArtifact("post:writing")} />
          </> : <>
            <RiLoader4Line className="size-6 animate-spin text-foreground-icon-tertiary motion-reduce:animate-none" aria-hidden />
            <p className="text-body-medium text-text-primary">{t("Your AI is writing… 0:42")}</p>
            <Line>{t("As Sarah, for Wed 8:30 AM. You can leave; it keeps writing.")}</Line>
          </>}
        </div>
      ) : editing ? (
        <div className="rounded-2xl bg-background-primary-default p-4 ring-1 ring-separator-border">
          <AutoTextarea aria-label={t("Post text")} value={text} onChange={(e) => setText(e.target.value)} className="w-full resize-none bg-transparent text-body-regular text-text-primary outline-none" />
          <div className="flex justify-end pt-2"><Primary label={t("Done editing")} variant="secondary" onClick={() => { setEditing(false); void runAction("linkedin.savePost", { id, text }); }} /></div>
        </div>
      ) : (
        <button type="button" onClick={() => setEditing(true)} title={t("Click to edit")} className="cursor-text rounded-2xl text-start"><LinkedInPost who={who} text={text} media={media} when={variant === "posted" ? t("5d") : t("Now")} device={device} stats={variant === "posted" ? { reactions: 71, comments: 22, reposts: 4 } : undefined} /></button>
      )}

      {!writing && base.status !== "You post this" && variant !== "posted" && (
        <div className="flex flex-wrap gap-1.5 px-1">
          {[msg("Rewrite the opening"), msg("Shorter"), msg("Add a story"), msg("Add proof")].map((q) => <button key={q} type="button" onClick={() => setAiChanged(true)} className="flex min-h-11 cursor-pointer items-center rounded-full border border-separator-border bg-background-primary-default px-3 text-body-2-medium text-text-primary hover:bg-background-primary-hover lg:min-h-8">{q}</button>)}
          <input aria-label={t("Tell your AI what to change")} placeholder={t("Or say what to change…")} className="h-11 min-w-48 flex-1 rounded-full bg-background-primary-default px-3 text-body-2-regular text-text-primary outline-none ring-1 ring-border-button-default focus:ring-2 focus:ring-border-focus-ring lg:h-8" />
        </div>
      )}

      <Tabs items={[["settings", "Post settings"], ["checks", toFix ? `Checks · ${toFix} to fix` : "Checks"], ["history", "History"]]} value={tab} onChange={setTab} />
      {tab === "settings" && (
        <Group>
          <Row label={t("Posts as")} value={base.who === "page" ? "Fernway page (you post it)" : who.name} />
          <Row label={t("When")} value={base.when} />
          <Row label={t("Format")} value={base.format} />
          {base.media === "carousel" && <Row label={t("Slides")} sub={t("10 slides · Fernway navy (main style) · made by Creatives")} value={<span className="flex gap-1">{samples.deck.slice(0, 3).map((s, i) => <span key={i} className="w-8"><Slide s={s} n={i + 1} of={10} /></span>)}</span>} />}
          {base.media === "picture" && <Row label={t("Picture")} sub={t("Made by Creatives · 1:1")} value={<Primary label={t("Change")} variant="ghost" onClick={runFlow("linkedin", "infographic")} />} />}
          <Row label={t("First comment")} sub={t("The link goes here, so the post isn't held back")} value={<span className="text-body-2-regular text-text-secondary">{"fernway.io/blog/soc2-contracts"}</span>} />
          <Row label={t("Why this post")} sub={variant === "carousel" ? t("Checklist posts get 3× the usual saves (Knowledge)") : t("You asked on Fri: “write about our SOC 2”")} />
          <Row label={t("Facts used")} sub={t("Passed SOC 2 Type II in November · 38 documents sent to the auditor")} value="2" />
          <Row label={t("Ask before naming a competitor")} sub={t("None named")}><Toggle label={t("Ask before naming a competitor")} on /></Row>
        </Group>
      )}
      {tab === "checks" && (
        <Group>
          {variant === "tofix" || variant === "blocked" ? <>
            <Row label={<span className="text-text-secondary">{t("Blank to fill: [NEED: customer count]")}</span>} sub={t("Add the number, or remove the line")}>{fixed.blank ? <Done onUndo={() => unfix("blank")}>{fixed.blank}</Done> : <Primary label={t("Fix with your AI")} variant="secondary" onClick={() => fix("blank", t("Your AI removed the line"))} />}</Row>
            <Row label={<span className="text-text-secondary">{t("Opening is 260 characters (cut at 210)")}</span>} sub={t("LinkedIn shows “…see more” after 210")}>{fixed.opening ? <Done onUndo={() => unfix("opening")}>{fixed.opening}</Done> : <Primary label={t("It's OK")} variant="ghost" onClick={() => fix("opening", t("Kept as it is"))} />}</Row>
          </> : null}
          <Row label={t("Length")} sub={t("1,300 or fewer characters")} value={<Status size="sm">{text.length}</Status>} />
          {!toFix && <Row label={t("Opening")} sub={t("Fits before “…see more”")} value={<Status size="sm">134 / 210</Status>} />}
          <Row label={t("Opens with a question")} value={<Status size="sm">{t("No")}</Status>} />
          <Row label={t("Competitor named")} value={<Status size="sm">{t("None")}</Status>} />
          <Row label={t("Facts used")} sub={t("Every number is in Knowledge")} value={<Status size="sm">{t("2 of 2")}</Status>} />
        </Group>
      )}
      {tab === "history" && (
        <Group>
          <Row label={t("Your AI changed it")} sub={t("Shorter, ended on the demo link · Sun 9:14 AM")} value={undone ? <Done onUndo={() => setUndone(false)}>{t("Undone")}</Done> : <Quiet onClick={() => setUndone(true)}>{t("Undo")}</Quiet>} />
          <Row label={t("You edited the second line")} sub={t("Sun 9:10 AM")} />
          <Row label={t("Your AI wrote it (Claude)")} sub={t("Fri 4:02 PM · from “write about our SOC 2”")} />
        </Group>
      )}
    </div>
  );
}

function StepBar({ at }: { at: number }) {
  return (
    <div className="flex flex-col gap-1.5 px-1">
      <p className="text-body-2-regular text-text-secondary"><span className="text-body-2-medium text-text-primary">{STEPS[at]}</span> {t("· step")}{at + 1} {t("of")}{STEPS.length}</p>
      <span className="block h-1 w-full overflow-hidden rounded-full bg-background-tertiary-default"><span className="block h-full rounded-full bg-accent-500" style={{ width: `${((at + 1) / STEPS.length) * 100}%` }} /></span>
    </div>
  );
}
