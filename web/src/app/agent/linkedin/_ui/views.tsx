"use client";
import { t, msg, tn } from "@/lib/i18n";
// LinkedIn's header-switcher views: Calendar, Posts and Comments are
// worked through row by row (tables sized to their rows), Results is the one analytics view (stat cards, a chart, the
// table). Each starts with one quiet line of facts worked out from the rows below it, and one primary action.
import { RiBarChart2Line, RiCalendarLine, RiChat3Line, RiFileList3Line } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import { addIntents, addViews, ChartCard, ClayTable, goView, Loaded, peekView, ResultsLayout, routeAsk, useFrame, useView, ViewFocus, type TableSpec } from "@/components/agent-ui/kit";
import type { LinkedInCommentsView, LinkedInPostResult, LinkedInWeekView } from "@/contracts/linkedin";
import { col, runFlow, table } from "../_shared/patterns";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { LiveViewList } from "./live";
import { LiveComments } from "./live-trending";
import { dayKey, mondayOf, PostCalendar, rangeLabel, WeekNav, type CalPost } from "./calendar";
import { POSTERS } from "../_shared/visuals";

const KEY = "linkedin";
const primary = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full bg-linear-to-b from-accent-500 to-accent-600 px-3.5 text-body-medium text-white max-lg:h-11";
const quiet = "inline-flex min-h-11 cursor-pointer items-center rounded-lg px-2.5 text-body-medium whitespace-nowrap text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary lg:min-h-8";
const Primary = ({ children, onClick }: { children: ReactNode; onClick: () => void }) => <button type="button" className={primary} onClick={onClick}>{children}</button>;
const Quiet = ({ children, onClick }: { children: ReactNode; onClick: () => void }) => <button type="button" className={quiet} onClick={onClick}>{children}</button>;
const box = (spec: TableSpec) => <ClayTable spec={{ ...spec, phoneKeep: false, fit: true }} />;
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
const fmt = (x: number) => x.toLocaleString("en-US");

function CalendarView() {
  return <Loaded q={useView("linkedin.week")}>{(d) => <CalendarBody d={d} />}</Loaded>;
}
function CalendarBody({ d }: { d: LinkedInWeekView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  // The demo's two weeks (from Mon Dec 7, 2026) as the same calendar a real company gets.
  const [start, setStart] = useState(() => mondayOf(new Date("Dec 7, 2026")));
  const posts: CalPost[] = d.rows.map((p) => ({ id: p.id, day: dayKey(new Date(`${p.date}, 2026`)), time: p.time, title: p.title, who: p.whoName, photo: p.who === "page" ? null : POSTERS[p.who].photo, page: p.who === "page", format: p.format, status: p.status, why: p.why }));
  return <>
    <ViewFocus facts={[t("{value1} in the next two weeks", { value1: tn(s.total, "{count} post", "{count} posts") }), t("{value1} to approve", { value1: s.toApprove }), t("{value1} held", { value1: s.held }), t("{value1} you post yourself", { value1: s.youPost }), s.nextWhen && `next ${s.nextWhen}`]}
      actions={<><Primary onClick={() => openArtifact("week")}>{t("Open the week")}</Primary><Quiet onClick={runFlow(KEY, "plan")}>{t("Plan my week")}</Quiet></>} />
    <div className="flex flex-col gap-3"><WeekNav start={start} onMove={setStart} label={rangeLabel(start, 14)} />
      <PostCalendar start={start} days={14} posts={posts} onOpen={(id) => { const p = d.rows.find((x) => x.id === id); openArtifact(!p ? "week" : p.who === "page" ? "post:page" : p.format === "Poll" ? "post:poll" : p.format === "Carousel" ? "post:carousel" : "post"); }} /></div>
  </>;
}

const postsTable = (name: string, posts: LinkedInPostResult[]) => table(name, [t("post"), t("posts")], [col("t", t("Post"), "text", 300), col("d", t("Posted"), "text", 90), col("impressions", t("Impressions"), "number", 120, true), col("reactions", t("Reactions"), "number", 100, true), col("comments", t("Comments"), "number", 100, true), col("clicks", t("Clicks"), "number", 80, true)],
  posts.map((p) => ({ t: p.t, d: p.d, impressions: fmt(p.impressions), reactions: p.reactions, comments: p.comments, clicks: p.clicks })));

function PostsView() {
  const { openArtifact } = useFrame();
  return <Loaded q={useView("linkedin.results")}>{(d) => {
    const s = d.summary;
    return <>
      <ViewFocus facts={[t("{value1} posted", { value1: tn(s.posted, "{count} post", "{count} posts") }), t("{value1} impressions", { value1: fmt(s.impressionsTotal) }), t("{value1} comments", { value1: fmt(s.commentsTotal) }), s.best && `best: ${s.best}`]}
        actions={<><Primary onClick={runFlow(KEY, "post")}>{t("Write a post")}</Primary><Quiet onClick={runFlow(KEY, "trending")}>{t("Find what to post about")}</Quiet></>} />
      {/* A posted row opens the post: its numbers, who engaged and "Turn engagers into a list". */}
      {box({ ...postsTable("Posts", d.rows), onRecord: () => openArtifact("post:posted") })}
    </>;
  }}</Loaded>;
}

function CommentsView() {
  return <Loaded q={useView("linkedin.comments")}>{(d) => <CommentsBody d={d} />}</Loaded>;
}
function CommentsBody({ d }: { d: LinkedInCommentsView }) {
  const { openArtifact } = useFrame();
  const s = d.summary;
  const spec = table(t("Comments"), [t("comment"), t("comments")], [col("who", t("Person"), "person", 150), col("kind", t("What"), "pick", 130), col("on", t("On"), "text", 240), col("draft", t("Your draft"), "text", 340)],
    d.rows.map((r) => r.kind === "pick" ? { who: r.who, kind: t("Comment on"), on: r.snippet, draft: r.draft } : { who: r.who, kind: t("Reply to"), on: `${r.text} (on ${r.on})`, draft: r.draft }),
    { onRecord: () => openArtifact("comments") });
  return <>
    <ViewFocus facts={[t("{value1} worth a comment today", { value1: tn(s.picks, "{count} post", "{count} posts") }), t("{value1} waiting", { value1: tn(s.replies, "{count} reply", "{count} replies") }), t("each has a draft · you post them yourself")]}
      actions={<Primary onClick={() => openArtifact("comments")}>{t("Open comments")}</Primary>} />
    {box(spec)}
  </>;
}

function ResultsView() {
  return <Loaded q={useView("linkedin.results")}>{(d) => {
    const s = d.summary;
    const sorted = [...d.rows].sort((a, b) => b.impressions - a.impressions);
    return (
      <ResultsLayout
        stats={[
          { label: t("Impressions this week"), value: fmt(s.impressionsNow), change: s.impressionsChange, spark: s.impressions, vs: t("vs last week") },
          { label: t("Followers"), value: fmt(s.followersNow), change: s.followersNew, suffix: "", spark: s.followers, vs: t("new this week") },
          { label: t("Reactions a post"), value: fmt(s.reactionsPerPost), vs: t("{value1} below", { value1: tn(s.posted, "{count} post", "{count} posts") }) },
          { label: t("Comments a post"), value: fmt(s.commentsPerPost), vs: t("{value1} below", { value1: tn(s.posted, "{count} post", "{count} posts") }) },
        ]}
        chart={<ChartCard title={t("Impressions a week")} value={fmt(s.impressionsNow)} caption={t("Sarah · last {value1} weeks · from LinkedIn", { value1: s.weeks.length })} data={s.weeks.map((label, i) => ({ label, impressions: s.impressions[i]! }))} series={[{ key: "impressions", label: t("Impressions"), color: "blue" }]} className="h-[260px]" />}>
        {box(postsTable("Post results", sorted))}
      </ResultsLayout>
    );
  }}</Loaded>;
}

addViews(KEY, [
  { id: "calendar", label: msg("Calendar"), open: "week", contract: "linkedin.week", icon: RiCalendarLine, count: () => (liveCompany() ? undefined : peekView("linkedin.week")?.summary.total), placeholder: msg("Ask about your calendar…"), render: () => (liveCompany() ? <LiveViewList which="calendar" /> : <CalendarView />) },
  { id: "posts", label: msg("Posts"), open: "results", contract: "linkedin.results", icon: RiFileList3Line, placeholder: msg("Ask about your posts…"), render: () => (liveCompany() ? <LiveViewList which="posts" /> : <PostsView />) },
  { id: "comments", label: msg("Comments"), open: "comments", contract: "linkedin.comments", icon: RiChat3Line, count: () => (liveCompany() ? undefined : peekView("linkedin.comments")?.summary.total), placeholder: msg("Ask about comments…"), render: () => (liveCompany() ? <LiveComments /> : <CommentsView />) },
  { id: "results", label: msg("Results"), open: "results", contract: "linkedin.results", icon: RiBarChart2Line, placeholder: msg("Ask about your results…"), render: () => (liveCompany() ? <LiveViewList which="results" /> : <ResultsView />) },
]);

const VIEW_ASKS: [string, string, string[]][] = [ // data-ok: typed-ask phrases (UI config)
  ["calendar", msg("Calendar"), ["calendar", msg("my calendar"), msg("show calendar"), msg("show the calendar")]],
  ["posts", msg("Posts"), ["posts", msg("my posts"), msg("show posts"), msg("all posts")]],
  ["comments", msg("Comments"), ["comments", msg("show comments"), msg("my comments")]],
  ["results", msg("Results"), ["results", msg("show results"), msg("my results"), msg("show my results")]],
];
addIntents(VIEW_ASKS.map(([id, label, phrases]) => ({ id: `${KEY}:view:${id}`, label, agent: KEY, sub: t("LinkedIn › view"), phrases, go: () => goView(KEY, id) })));

/** A short ask that names a view ("comments", "show results") opens it, before LinkedIn's own words start a flow. */
export const isViewAsk = (text: string) => text.trim().split(/\s+/).length <= 3 && !!routeAsk(text, KEY).hit?.id.startsWith(`${KEY}:view:`);
