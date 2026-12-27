"use client";
import { msg, t } from "@/lib/i18n";
// LinkedIn in the chat-first frame (phase-a/linkedin/flows.md L1–L9, T and the shared states): flows, Work, greeting,
// typed-word routing, artifacts, and every state as a scene with its own address (/agent/linkedin?state=<id>).
import { RiImageLine, RiFileTextLine, RiFireLine, RiCalendarLine, RiChat3Line, RiBarChartBoxLine, RiMicLine, RiPenNibLine, RiToolsLine, RiUserVoiceLine } from "@remixicon/react";
import { useState, type ReactNode } from "react";
import type { FrameArtifact } from "@/components/agent-ui/kit";
import { AutoOpen } from "../_shared/auto-open";
import { AiConnect, Ask, ConnectTool, FlowCard, Line, PickOne, Progress, Spend, StopCard, Card, Done, Primary } from "../_shared/cards";
import { LinkedInPost, POSTERS, SlideStrip, PostCarousel } from "../_shared/visuals";
import type { MediaSpec, MFlow, MMsg, MScene } from "../_shared/types";
import { useThing, useView } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { CommentsView, PointsView, ResultsView, TalkView, ToolView, TrendingView, VoiceView } from "./more";
import { LinkedInProfile } from "./profile";
import { PostView, WeekView } from "./week-post";
import { LivePostResults, LiveTalk, LiveTools, LiveWrite } from "./live-more";
import { LivePeople, LivePost, LiveStart, LiveVoice, LiveWeek } from "./live";
import { LivePicture, LivePictureLook, LivePictureNew, LivePictures } from "./live-pictures";
import { LiveComments, LiveTrending } from "./live-trending";
import { registerLinkedIn } from "./patterns";
import { runFlow } from "../_shared/patterns";

/** Demo: the review's 3 changes go into next week's plan (shown as done, with Undo). */
function UseInPlan() {
  const [on, setOn] = useState(false);
  return on ? <Done onUndo={() => setOn(false)}>{t("Next week's plan uses these 3 changes")}</Done> : <Primary label={t("Use these in next week's plan")} onClick={() => setOn(true)} />;
}
import { isViewAsk } from "./views";
import { asksLive } from "@/components/agent-frame/ask-reply";

const L = "linkedin" as const;
const li = (say?: string | string[], node?: ReactNode, face?: "idle" | "thinking" | "needs" | "waiting" | "done" | "stopped" | "off"): MMsg => ({ from: L, say, node, face });
const you = (localT: string): MMsg => ({ you: localT });

export const FLOWS: MFlow[] = [ // data-ok: the agent's flow catalog is product config (names, steps, list prices), not company data
  { id: "plan", group: msg("Write"), name: msg("Plan my week"), line: msg("Ideas for each posting slot → you approve → your AI writes"), ask: msg("Plan my week"), pic: msg("Next week's posts, planned for you"), steps: [{ name: msg("Plan the slots") }, { name: msg("You approve the plan") }, { name: msg("Your AI writes") }, { name: msg("You approve each post") }, { name: msg("Posted") }] },
  { id: "post", group: msg("Write"), name: msg("Write a post"), line: msg("Topic → your AI writes → checks → you approve → posted"), ask: msg("Write a post"), pic: msg("In your voice, checked before it goes"), steps: [{ name: msg("Topic") }, { name: msg("Your AI writes") }, { name: msg("Checks") }, { name: msg("You approve") }, { name: msg("Posted") }] },
  { id: "carousel", group: msg("Write"), name: msg("Make a carousel"), line: msg("8–12 slides in your main style, made by Creatives"), price: "$0.28", ask: msg("Make a carousel"), pic: msg("Slides in your saved style"), steps: [{ name: msg("Topic") }, { name: msg("Make 10 slides"), price: "$0.28" }, { name: msg("You approve") }, { name: msg("Posted") }] },
  { id: "infographic", group: msg("Write"), name: msg("Make an infographic"), line: msg("One picture for a post, made by Creatives in your main style"), price: "$0.06", ask: msg("Make an infographic for a post"), steps: [{ name: msg("Topic") }, { name: msg("Creatives makes it"), price: "$0.06" }, { name: msg("You approve") }, { name: msg("Posted with the post") }] },
  { id: "talk", group: msg("Write"), name: msg("Turn a talk into posts"), line: msg("A webinar or podcast transcript → 5–10 posts"), ask: msg("Turn a talk into posts"), steps: [{ name: msg("Upload the transcript") }, { name: msg("Your AI finds posts") }, { name: msg("Add to drafts") }] },
  { id: "release", group: msg("Write"), name: msg("Turn release notes into a post"), line: msg("What you shipped, as a post (and a newsletter section)"), ask: msg("Turn our release notes into a post"), steps: [{ name: msg("Paste the notes") }, { name: msg("Your AI writes") }, { name: msg("You approve") }] },
  { id: "trending", group: msg("Find"), name: msg("Find what to post about"), line: msg("Trending posts on LinkedIn and X, then talking points"), price: "$0.003 a topic", ask: msg("What's trending in contract AI?"), pic: msg("What's working on LinkedIn and X"), steps: [{ name: msg("Pick topics") }, { name: msg("Read trending posts"), price: "$0.003 a topic" }, { name: msg("Talking points") }, { name: msg("Write the post") }] },
  { id: "points", group: msg("Find"), name: msg("Talking points"), line: msg("Points from trending posts, in your voice"), ask: msg("Give me talking points on contract AI"), steps: [{ name: msg("Read trending posts") }, { name: msg("Your AI makes points") }] },
  { id: "comment", group: msg("Find"), name: msg("Comment today"), line: msg("Up to 10 posts worth a comment, each with a draft"), ask: msg("Who should I comment on today?"), pic: msg("Posts worth a comment, drafted"), steps: [{ name: msg("Pick today's posts") }, { name: msg("Your AI drafts") }, { name: msg("You comment") }] },
  { id: "results", group: msg("Track"), name: msg("How my posts did"), line: msg("Impressions, followers, what to post again"), ask: msg("How did my posts do?"), steps: [{ name: msg("Read LinkedIn") }] },
  { id: "review", group: msg("Track"), name: msg("Review my last 8 weeks"), line: msg("What worked and 3 changes for next month"), ask: msg("Review my last 8 weeks"), steps: [{ name: msg("Read 8 weeks") }, { name: msg("Your AI reviews") }] },
  { id: "setup", group: msg("Set up"), name: msg("Set up LinkedIn"), line: msg("Voice, posting days, first week"), ask: msg("Set up LinkedIn"), steps: [{ name: msg("Your voice") }, { name: msg("Posting days") }, { name: msg("First week") }, { name: msg("Connect LinkedIn") }] },
  { id: "invite", group: msg("Set up"), name: msg("Invite a teammate to post"), line: msg("They connect their own LinkedIn from a link"), ask: msg("Add Marcus, sales rep, Thursdays"), steps: [{ name: msg("Add them") }, { name: msg("Send the link") }, { name: msg("They connect") }] },
];
const flow = (id: string) => FLOWS.find((f) => f.id === id)!;


// ------------------------------------------------------------------ cards used in several states
/** Next week's plan rows, read from the week view (a hook: Ask calls it while it draws). */
function usePlanRows(): [string, ReactNode][] {
  const d = useView("linkedin.week").data;
  return (d?.rows ?? []).filter((p) => d!.summary.planIds.includes(p.id)).map((p) => [`${p.day} ${p.time}`, <span key={p.id} title={t("Why: {value1}", { value1: p.why })}>{p.whoName} · {p.format} · {p.title}</span>]);
}
const planRows = () => usePlanRows;
/** A post's text, read from its thing. */
function PostText({ id, who }: { id: string; who: (typeof POSTERS)[keyof typeof POSTERS] }) {
  return <LinkedInPost who={who} text={useThing("linkedin.post", id).data?.summary.text ?? ""} />;
}
const PlanCard = (o: { state?: "open" | "done" | "waiting" | "readonly"; result?: string; editor?: boolean } = {}) => (
  <Ask title={t("Approve next week · 4 posts")} meta={t("Free · your AI writes")} rows={planRows()} state={o.state} result={o.result}
    primary={{ label: o.editor ? t("Send to Jordan to approve") : t("Approve the plan"), result: o.editor ? t("Waiting for Jordan") : t("Approved · your AI is writing 4 posts"), then: o.editor ? undefined : [li(undefined, <FlowCard name={t("Plan my week")} steps={flow("plan").steps} at={2} line={t("Your AI is writing 4 posts · 2 of 4 · usually under a minute each…")} />, "thinking")] }}
    secondary={{ label: t("Open"), open: "week" }} third={{ label: t("Not now") }} teammate />
);
const PostApprove = (o: { state?: "open" | "done"; marcus?: boolean; disabled?: string; editor?: boolean; result?: string } = {}) => (
  <Ask title={o.marcus ? t("Post on LinkedIn · Thu Dec 10, 10:00 AM · as Marcus") : t("Post on LinkedIn · Wed Dec 9, 8:30 AM · as Sarah")} state={o.state} result={o.result ?? t("Scheduled · Wed Dec 9, 8:30 AM")}
    primary={{ label: o.editor ? t("Approve and schedule") : o.marcus ? t("Ask Marcus to approve") : t("Approve and schedule"), disabled: o.editor ? t("You can edit; a post goes out as Sarah, so Sarah approves it") : o.disabled, result: o.marcus ? t("Waiting for Marcus") : undefined }}
    secondary={{ label: t("Edit"), open: "post" }} third={{ label: t("Not now") }} teammate={o.editor ? "Sarah" : !o.marcus}>
    <div className="max-h-[300px] overflow-hidden rounded-xl [mask-image:linear-gradient(to_bottom,black_75%,transparent)]">{o.marcus ? <LinkedInPost who={POSTERS.marcus} text="I've been on 40 sales calls this quarter where a clause library came up." /> : <PostText id="soc2" who={POSTERS.sarah} />}</div>
  </Ask>
);
const Group4 = (o: { n?: number; state?: "open" | "done" } = {}) => {
  const n = o.n ?? 4;
  return (
    <Ask title={t("Approve {n} posts", { n })} meta={n > 4 ? t("3 shown · +{value1} in the Week", { value1: n - 3 }) : t("Next week")} state={o.state} result={t("Approved {n} posts · scheduled · Undo for 10 s", { n })}
      primary={{ label: t("Approve {n} posts", { n }) }} secondary={{ label: t("Open the week"), open: "week:written" }} third={{ label: t("Not now") }} teammate>
      <div className="flex flex-col gap-2">
        {[["Tue 8:30 AM", "Sarah · Carousel", "5 clauses to check before a contract renews"], ["Thu 8:30 AM", "Sarah · Text", "Why we stopped saying “contract management”"], ["Thu 1:00 PM", "Marcus · Poll", "How far ahead do you review renewals?"]].map(([d, w, localT]) => (
          <div key={localT} className="flex items-center gap-3 rounded-xl bg-background-secondary-default px-3 py-2"><span className="w-24 shrink-0 text-body-2-regular text-text-tertiary tabular-nums">{d}</span><span className="flex min-w-0 flex-col"><span className="truncate text-body-medium text-text-primary">{localT}</span><span className="text-body-2-regular text-text-tertiary">{w}</span></span></div>
        ))}
      </div>
    </Ask>
  );
};
const SignedOut = () => <ConnectTool tool="LinkedIn" title={t("LinkedIn signed you out on Dec 4")} line={t("2 posts are held. They go out by themselves when you reconnect.")} />;
const AiCard = (what = "4 posts") => <AiConnect title={t("Connect your AI to write {what}", { what })} later={t("{what} waiting for your AI", { what })} />;
const TrendingAsk = (state?: "open" | "done") => (
  <Ask title={t("Read trending posts")} meta="$0.009" line={t("contract AI, CLM, legal ops · LinkedIn (last week) and X (last 2 days)")} state={state} result="Found 42 posts · 2 talking points are on X but not yet on LinkedIn"
    primary={{ label: t("Read trending posts"), price: "$0.009", then: [li("Found 42 posts. 2 talking points are on X but not yet on LinkedIn.", <Ask title={t("Read them every morning?")} meta={t("$0.09 a month")} line={t("Off until you say yes. You can pause or skip any morning.")} primary={{ label: t("Turn on every morning"), result: t("On · every morning 7:00 AM · $0.09 a month") }} secondary={{ label: t("Open trending posts"), open: "trending" }} third={{ label: t("Not now") }} />)] }}
    secondary={{ label: t("Change topics"), open: "trending:topics" }} />
);
const WriteFlow = (at: number, line: string, fail?: boolean) => <FlowCard name={t("Write a post · SOC 2 in a day")} steps={flow("post").steps} at={at} line={line} fail={fail} open="post" openLabel={t("Open the post")} />;

// ------------------------------------------------------------------ the spec
export const linkedinSpec: MediaSpec = {
  key: L,
  fresh: msg("What should we post?"),
  attach: [{ id: "talk", label: msg("Upload talk notes"), hint: msg("Transcript .txt, .vtt, .srt · up to about 60 min"), accept: ".txt,.vtt,.srt,text/plain,text/vtt" }],
  onAttach: (k) => (k.includes("talk") ? "Got the transcript. I'll find 5–10 posts in it; open Turn a talk into posts to tick the ones you want." : undefined),
  groups: ["Write", "Find", "Track", "Set up"],
  flows: FLOWS,
  pictures: ["plan", "post", "carousel", "trending"],
  chips: ["plan", "post", "comment", "results"],
  scenes: [],
  row: {},

  start: (id) => {
    const live = liveFirstJob(id); if (live) return live;
    const f = flow(id);
    switch (id) {
      case "plan": return [li("Next week is planned: 4 posts (Sarah 2, Marcus 1, Fernway page 1).", PlanCard())];
      case "post": return [li("Writing it as Sarah for Tue Dec 15, 8:30 AM. What's it about? I'll start from your last idea: SOC 2 in a day.", <>{WriteFlow(1, "Your AI is writing… 0:12")}<AutoOpen id="post:writing" /></>, "thinking")];
      case "carousel": return [li("Creatives makes the slides in your main style (Fernway navy). Here's the price first.", <Spend title={t("Make a 10-slide carousel · 5 clauses to check before a contract renews")} price="$0.28" line={t("Your AI writes the words; the slides are drawn and checked. Usually 10–15 minutes; you can leave.")} primary="Make the carousel" running={t("Making slide 4 of 10 · about 8 min left")} />)];
      case "infographic": return [li("Creatives makes it in your main style (Fernway navy); I post it with Tuesday's post.", <Spend title={t("Make an infographic · 5 clauses to check before a contract renews")} price="$0.06" line={t("Your AI writes the words; the picture is drawn and checked, then attached to the post for your approval.")} primary="Make the infographic" running={t("Creatives is drawing it · about 2 min")} />)];
      case "talk": return [li(undefined, <Ask title={t("Turn a talk into posts")} line={t("Paste the text, or drop a .txt, .vtt or .srt file (up to about 60 minutes).")} primary={{ label: t("Upload a file"), open: "talk" }} secondary={{ label: t("Paste text"), open: "talk" }} />)];
      case "release": return [li("Paste your release notes or a link to them.", <Ask title={t("Turn release notes into a post")} line={t("Q4 release: clause search, renewal emails, SOC 2 report (from fernway.io/changelog).")} primary={{ label: t("Write the post"), open: "post:writing", result: t("Your AI is writing it") }} secondary={{ label: t("Add a newsletter section"), result: t("Added to issue #8's plan") }} />)];
      case "trending": return [li(undefined, TrendingAsk())];
      case "points": return [li("6 talking points on contract AI. Two are on X but not yet on LinkedIn.", <Ask title={t("6 talking points on contract AI")} primary={{ label: t("Write the post"), open: "post:writing" }} secondary={{ label: t("Open talking points"), open: "points" }} />)];
      case "comment": return [li("8 posts worth a comment today. Each has a draft; you post them yourself.", <Ask title={t("8 posts worth a comment today")} primary={{ label: t("Open comments"), open: "comments" }} />)];
      case "results": return [li("This week: 3 posts out, 31 comments. Post numbers need LinkedIn's permission we're still waiting on; your posts and links are here.", <Ask title={t("Your last 12 weeks")} line={t("24 posts · 3 a week on average · Nov 18 carousel got the most comments")} primary={{ label: t("Open my posts"), open: "results:unavailable" }} />)];
      case "review": return [li(undefined, <Card title={t("Reviewing your last 8 weeks…")}><Progress line={t("Your AI is reading 16 posts and their comments")} value={5} max={16} /></Card>, "thinking")];
      case "setup": return [li("I read fernway.io. Here's how I'd write for you.", <Ask steps={{ flow: "Set up LinkedIn", names: f.steps.map((x) => x.name), at: 0 }} title={t("Your voice and topics")} line={t("Her voice: plain, calm, practical. 6 themes from your site. LinkedIn is asked before your first post.")} primary={{ label: t("Looks right"), result: t("Voice confirmed"), then: [li(undefined, <DaysCard />)] }} secondary={{ label: t("Edit"), open: "voice" }} />)];
      case "invite": return [li(undefined, <AddMarcus />)];
      default: return [];
    }
  },
  route: (text) => {
    if (isViewAsk(text)) return null;
    const localT = text.toLowerCase();
    const go = (id: string) => [...linkedinSpec.start(id)];
    if (/carousel|slides/.test(localT)) return go("carousel");
    if (/plan|week/.test(localT)) return go("plan");
    if (/trend|what to post|viral|topic/.test(localT)) return go("trending");
    if (/comment|reply|replies/.test(localT)) return go("comment");
    if (/how did|stats|numbers|results|impression|follower/.test(localT)) return go("results");
    if (/talk|transcript|webinar|podcast/.test(localT)) return go("talk");
    if (/release|shipped|changelog/.test(localT)) return go("release");
    if (/marcus|teammate|invite/.test(localT)) return go("invite");
    if (/set ?up|voice/.test(localT)) return go("setup");
    if (/write|draft|post about|post on/.test(localT)) return go("post");
    if (/find linkedin posts|search linkedin/.test(localT)) return [li(undefined, <ToolCard />)];
    if (/^(hi|hello|hey|thanks)/.test(localT)) return [li("Want me to plan next week, or write something now?")];
    // A real company's questions go to its AI (the chat's ask path); the scripted answer is the demo's.
    if (/\?|why|what|which|should/.test(localT) && asksLive()) return null;
    if (/\?|why|what|which|should/.test(localT)) return [li("Your AI says: checklist posts get about 3× your usual saves, and Tuesday mornings do best for you. Two things worth doing next:", <Ask title={t("Worth doing next")} primary={{ label: t("Make a carousel"), price: "$0.28", flow: "carousel" }} secondary={{ label: t("Plan my week"), flow: "plan" }} />)];
    return null;
  },
  resolve: (id): FrameArtifact | null => {
    const [k, v] = id.split(":");
    // A real company: the panels on its own saved LinkedIn (the posts the worker sends), never the demo's.
    if (liveCompany()) switch (k) {
      case "week": return { id, label: t("Week"), icon: RiCalendarLine, content: <LiveWeek key={id} />, wide: true };
      // No post named: a new post (nothing saved until there's text or a start is picked).
      case "post": return v ? { id, label: t("Post"), icon: RiPenNibLine, content: <LivePost key={id} id={v} />, wide: true } : { id, label: t("Write a post"), icon: RiPenNibLine, content: <LiveWrite key={id} />, wide: true };
      case "results": return { id, label: t("How my posts did"), icon: RiBarChartBoxLine, content: <LivePostResults key={id} />, wide: true };
      // talk:ship = from what you shipped.
      case "talk": return { id, label: t("Talk into posts"), icon: RiMicLine, content: <LiveTalk key={id} src={v === "ship" ? "ship" : "talk"} />, wide: true };
      case "tool": return { id, label: t("Post search"), icon: RiToolsLine, content: <LiveTools key={id} />, wide: true };
      case "voice": return { id, label: t("Voice and days"), icon: RiFileTextLine, content: <LiveVoice key={id} /> };
      case "people": return { id, label: t("Who posts"), icon: RiUserVoiceLine, content: <LivePeople key={id} /> };
      case "pictures": return { id, label: t("Pictures"), icon: RiImageLine, content: <LivePictures key={id} />, wide: true };
      case "picture-new": { const [, post, kind] = id.split(":"); return { id, label: t("Make a picture"), icon: RiImageLine, content: <LivePictureNew key={id} post={post || undefined} kind={kind === "carousel" ? "carousel" : undefined} />, wide: true }; }
      case "picture-look": return { id, label: t("New style"), icon: RiImageLine, content: <LivePictureLook key={id} /> };
      case "trending": case "points": return { id, label: t("Trending"), icon: RiFireLine, content: <LiveTrending key={id} />, wide: true };
      case "comments": return { id, label: t("Comments"), icon: RiChat3Line, content: <LiveComments key={id} />, wide: true };
      case "picture": return v ? { id, label: t("Picture"), icon: RiImageLine, content: <LivePicture key={id} id={v} />, wide: true } : null;
    }
    switch (k) {
      case "week": return { id, label: t("Week"), icon: RiCalendarLine, content: <WeekView key={id} variant={v} />, wide: true, bleed: true };
      case "post": return { id, label: t("Post"), icon: RiPenNibLine, content: <PostView key={id} variant={v} />, wide: true };
      case "trending": return { id, label: t("Trending"), icon: RiFireLine, content: <TrendingView key={id} variant={v} />, wide: true };
      case "points": return { id, label: t("Talking points"), icon: RiUserVoiceLine, content: <PointsView key={id} variant={v} /> };
      case "comments": return { id, label: t("Comments"), icon: RiChat3Line, content: <CommentsView key={id} variant={v} />, wide: true };
      case "results": return { id, label: t("How my posts did"), icon: RiBarChartBoxLine, content: <ResultsView key={id} variant={v} />, wide: true };
      case "talk": return { id, label: t("Talk into posts"), icon: RiMicLine, content: <TalkView key={id} /> };
      case "voice": return { id, label: t("Voice"), icon: RiFileTextLine, content: <VoiceView key={id} variant={v} /> };
      case "tool": return { id, label: t("Post search"), icon: RiToolsLine, content: <ToolView key={id} variant={v} />, wide: true };
      default: return null;
    }
  },
  profile: <LinkedInProfile />,
};

/** A real company's first jobs (live): its own name, never the demo's Fernway. Cards that depend on a saved set-up read
 *  it when they show (SetupSwitch), never when the page opens; the next step opens its run panel (a server job). */
function liveFirstJob(id: string): MMsg[] | null {
  const co = liveCompany(); if (!co) return null;
  switch (id) {
    // The company's own saved LinkedIn (the posts the worker sends):.
    case "setup": return [li(undefined, <LiveStart what="setup" />)];
    case "plan": case "results": case "review": return [li(undefined, <LiveStart what="plan" />)];
    case "post": case "release": return [li(undefined, <LiveStart what="post" />)];
    case "points": case "trending": return [li(undefined, <LiveStart what="trending" />)];
    case "comment": return [li(undefined, <LiveStart what="comment" />)];
    case "carousel": case "infographic": return [li(undefined, <LiveStart what={id} />)];
    case "invite": return [li(undefined, <LiveStart what="people" />)];
    default: return null;
  }
}

function DaysCard() {
  return <Ask title={t("Posting days")} line={t("Tue and Thu, 8:30 AM ET, as Sarah. Change the day, time or who posts any time.")} rows={[["Days", "Tue · Thu"], ["Time", "8:30 AM New York"], ["Posts as", "Sarah Kim"]]} primary={{ label: t("Use these days"), result: t("Tue and Thu, 8:30 AM"), then: [li(undefined, <Ask title={t("Plan my first week")} line={t("4 posts · your AI writes them after you approve the plan.")} primary={{ label: t("Plan my first week"), result: t("Planning · it arrives here") }} />)] }} secondary={{ label: t("Change") }} />;
}
function AddMarcus() {
  return <Ask title={t("Add Marcus to LinkedIn")} rows={[["Name", "Marcus Reed"], ["Role", "sales rep"], ["Days", "Thursdays, 10:00 AM"], ["Voice", "Short, plain, numbers"]]} primary={{ label: t("Add Marcus"), result: t("Added"), then: [li(undefined, <LinkCard />)] }} secondary={{ label: t("Edit") }} />;
}
function LinkCard({ expired }: { expired?: boolean }) {
  return expired
    ? <Ask title={t("Marcus's link ran out")} line={t("It worked for 7 days (Dec 6 – 13). Send a new one.")} primary={{ label: t("Copy a new link"), result: t("Copied · works until Dec 20") }} />
    : <Ask title={t("Marcus connects his own LinkedIn")} line={t("Send him this link. It works for 7 days and needs no app sign-in.")} rows={[["Link", "gtme.link/li/fw-marcus-7k2"], ["Runs out", "Sun Dec 13"]]} primary={{ label: t("Copy connect link"), result: t("Copied · Work shows it until Marcus connects") }} secondary={{ label: t("Stop link"), result: t("Link stopped") }} />;
}
function ToolCard() {
  return <Ask title={t("LinkedIn post search")} meta="$0.003" line={t("“clause libraries” · last 30 days")} primary={{ label: t("Run"), price: "$0.003", open: "tool", result: t("Found 18 posts") }} />;
}

// ------------------------------------------------------------------ every state
const S = (id: string, flow: string, title: string, msgs: MMsg[] = [], o: Partial<MScene> = {}): MScene => ({ id, flow, title, msgs, greeting: "short", ...o });

export const SCENES: MScene[] = [
  // frame + shared
  S("new-chat", "Frame", "New chat: one question and 3 quiet suggestions", [], { greeting: "fresh" }),
  S("profile", "Frame", "Agent profile", [], { profile: true }),
  S("work", "Frame", "Work (LinkedIn): waiting on you, running, waiting on someone, scheduled, done", [], { open: ["work"], dark: true }),
  S("work-empty", "Frame", "Work empty: nothing scheduled", [li(undefined, <Card title="Nothing waiting on you."><Line>Nothing scheduled. Plan next week and I&apos;ll fill the slots.</Line><div className="pt-2"><Primary label="Plan my week" onClick={runFlow("linkedin", "plan")} /></div></Card>)], { open: ["work:empty"], row: { needs: 0, running: 0, stopped: undefined } }),
  S("flows", "Frame", "Flows panel at full width (picture cards + every flow)", [], { open: ["flows"], x: true }),
  S("ai-not-connected", "Shared states", "AI not connected: writing waits", [you("Approve the plan"), li(undefined, AiCard())]),
  S("ai-silent", "Shared states", "AI silent: Write it again", [li("Your AI didn't answer. Nothing was lost.", WriteFlow(1, "Your AI didn't answer in 5 minutes", true), "stopped")], { open: ["post:silent"] }),
  S("linkedin-not-connected", "Shared states", "LinkedIn not connected (asked at first schedule)", [you("Approve and schedule"), li(undefined, <ConnectTool tool="LinkedIn" title="Connect LinkedIn · 3 posts waiting" line="Posts go out as you, through your own LinkedIn sign-in." />)], { row: { stopped: undefined } }),
  S("signed-out", "Shared states", "LinkedIn signed you out (health check)", [li(undefined, SignedOut(), "stopped")], { dark: true }),
  S("unfinished-signin", "Shared states", "Unfinished sign-in (profile › Connections)", [], { profile: true }),
  S("wallet-empty", "Shared states", "Wallet empty: trending posts stopped", [you("What's trending in contract AI?"), li(undefined, <StopCard job="trending posts for “contract AI”" reason="Not enough in your wallet: it needs $0.003, the wallet has $0.00. Nothing was queued." fix="Add money" alt="Try again" altPrice="$0.003" need="$0.003" have="$0.00" />, "stopped")]),
  S("teammate-ask", "Shared states", "Ask a teammate: waiting for Marcus", [li(undefined, <Ask title="Approve next week · 4 posts" rows={planRows()} state="waiting" primary={{ label: "Approve the plan" }} teammate />, "waiting")]),
  S("teammate-edit", "Shared states", "Teammate (edit only): Approve disabled, Send to Sarah", [li(undefined, PostApprove({ editor: true }))], { role: "editor" }),
  S("teammate-view", "Shared states", "Teammate (view only): read-only cards", [li(undefined, PlanCard({ state: "readonly", result: "Sarah decides this" }))], { role: "viewer" }),
  S("refresh-mid-flow", "Shared states", "Refresh / back mid-flow: the card shows its step from the server", [li("Picking up where you were.", WriteFlow(3, "Step 4 of 5 · You approve the post"))], { open: ["post"] }),
  S("huge", "Shared states", "Huge lists: 14-day week with +N more, Work groups of 5", [li(undefined, Group4({ n: 12 }))], { open: ["week:huge"], x: true }),
  S("offline", "Shared states", "Offline: composer disabled", [], { offline: true, greeting: "full" }),

  // L1 set up
  S("setup-empty", "L1 Set up LinkedIn", "Never set up", [li("I post on LinkedIn for you and your team. Two minutes to set up.", <Ask title="Set up LinkedIn" line="Your voice, posting days and a first week. LinkedIn is asked before your first post." primary={{ label: "Set up LinkedIn", flow: "setup" }} />)], { row: { needs: 0, running: 0, stopped: undefined, last: "Not set up" } }),
  S("setup-reading", "L1 Set up LinkedIn", "Loading: reading fernway.io", [you("Set up LinkedIn"), li(undefined, <FlowCard name="Set up LinkedIn" steps={flow("setup").steps} at={0} line="Reading fernway.io…" />, "thinking")], { open: ["voice:reading"] }),
  S("setup-voice", "L1 Set up LinkedIn", "Waiting on you: voice and topics", [you("Set up LinkedIn"), li("I read fernway.io. Here's how I'd write for you.", <Ask steps={{ flow: "Set up LinkedIn", names: flow("setup").steps.map((x) => x.name), at: 0 }} title="Your voice and topics" line="Her voice: plain, calm, practical. 6 themes from your site." primary={{ label: "Looks right", result: "Voice confirmed" }} secondary={{ label: "Edit", open: "voice" }} />, "needs")], { open: ["voice"] }),
  S("setup-days", "L1 Set up LinkedIn", "Posting days", [li(undefined, <DaysCard />, "needs")]),
  S("setup-first-week", "L1 Set up LinkedIn", "Plan my first week", [li(undefined, <Ask title="Plan my first week" line="4 posts · your AI writes them after you approve the plan." primary={{ label: "Plan my first week" }} />, "needs")]),
  S("setup-done", "L1 Set up LinkedIn", "Done", [li("Set up. I'll plan next week every Friday and ask you before anything goes out.", <FlowCard name="Set up LinkedIn" steps={flow("setup").steps} at={3} line="Connect LinkedIn · asked before your first post" />, "done")]),
  S("setup-site-failed", "L1 Set up LinkedIn", "Failed: site unreadable", [li("I couldn't read fernway.io (the site didn't answer). Tell me about you in a line, or try again.", <Ask title="Tell me about you" line="One line is enough: who you are and who you write for." primary={{ label: "Try again" }} secondary={{ label: "Type it instead" }} />, "stopped")]),
  S("setup-teammate", "L1 Set up LinkedIn", "Teammate: Sarah sets up LinkedIn", [li(undefined, <Ask title="Your voice and topics" line="Sarah sets up LinkedIn." state="readonly" result="Sarah sets up LinkedIn" />)], { role: "editor" }),

  // L2 teammates
  S("invite-add", "L2 Teammates posting", "Add Marcus", [you("Add Marcus, sales rep, Thursdays"), li(undefined, <AddMarcus />)]),
  S("invite-link", "L2 Teammates posting", "Copy connect link (7 days)", [li("Marcus connects his own LinkedIn. Send him this link.", <LinkCard />)]),
  S("invite-waiting", "L2 Teammates posting", "Waiting on Marcus to connect", [li(undefined, <Ask title="Marcus hasn't connected" line="Link sent Dec 6 · runs out Dec 13" state="waiting" waitingOn="Waiting for Marcus since Dec 6 · runs out Dec 13" primary={{ label: "Copy link again" }} teammate />, "waiting")], { open: ["work"] }),
  S("invite-done", "L2 Teammates posting", "Marcus connected", [li("Marcus connected. His Thursday posts join next week's plan.", undefined, "done")], { profile: true }),
  S("invite-expired", "L2 Teammates posting", "Failed: link ran out", [li(undefined, <LinkCard expired />, "stopped")]),
  S("invite-signed-out", "L2 Teammates posting", "Failed: Marcus signed out later", [li(undefined, <Ask title="Marcus's LinkedIn signed out · 1 post held" line="It goes out when he reconnects. Send him a link." primary={{ label: "Copy reconnect link", result: "Copied · works for 7 days" }} />, "stopped")]),
  S("who-posts-empty", "L2 Teammates posting", "Empty: only you post (profile)", [], { profile: true }),
  { id: "connect-page", flow: "L2 Teammates posting", title: "Marcus's connect page (public, no app sign-in)", href: "/agent/linkedin/connect" },
  { id: "connect-page-done", flow: "L2 Teammates posting", title: "Marcus's connect page: done", href: "/agent/linkedin/connect?state=done" },
  { id: "connect-page-expired", flow: "L2 Teammates posting", title: "Marcus's connect page: link ran out", href: "/agent/linkedin/connect?state=expired" },

  // L3 plan the week
  S("plan-ready", "L3 Plan the week", "Waiting on you: Approve next week · 4 posts", [li("Next week is planned: 4 posts (Sarah 2, Marcus 1, Fernway page 1).", PlanCard(), "needs")], { dark: true }),
  S("plan-week", "L3 Plan the week", "Week artifact (day list in the panel)", [li("Next week is planned.", PlanCard(), "needs")], { open: ["week"] }),
  S("plan-week-x", "L3 Plan the week", "Week large view: 14 days, drag, Drafts lane", [li(undefined, PlanCard(), "needs")], { open: ["week"], x: true, dark: true }),
  S("plan-empty", "L3 Plan the week", "Empty: no posting days", [you("Plan my week"), li(undefined, <Ask title="You have no posting days yet" line="Pick days and I'll plan posts into them." primary={{ label: "Use Tue and Thu 8:30 AM", result: "Tue and Thu, 8:30 AM · planning" }} />)], { open: ["week:empty"] }),
  S("plan-loading", "L3 Plan the week", "Loading: week skeleton", [you("Plan my week"), li("Planning next week…", undefined, "thinking")], { open: ["week:loading"] }),
  S("plan-writing", "L3 Plan the week", "Running: your AI writes 4 posts", [li(undefined, PlanCard({ state: "done", result: "Approved · your AI is writing 4 posts" })), li(undefined, <FlowCard name="Plan my week" steps={flow("plan").steps} at={2} line="Your AI is writing 4 posts · 2 of 4 · usually under a minute each…" />, "thinking")], { row: { running: 2 } }),
  S("plan-waiting-marcus", "L3 Plan the week", "Waiting on Marcus to approve the plan", [li(undefined, <Ask title="Approve next week · 4 posts" rows={planRows()} state="waiting" waitingOn="Waiting for Marcus to approve the plan since Fri · reminded Sat 9:00" primary={{ label: "Approve the plan" }} teammate />, "waiting")]),
  S("plan-written", "L3 Plan the week", "Done: 4 posts written → Approve 4 posts", [li("4 posts written. Approve them when you're ready.", Group4(), "needs")], { open: ["week:written"] }),
  S("plan-failed-one", "L3 Plan the week", "Failed: AI error on one post (others continue)", [li("3 of 4 written. One didn't write; the others are ready.", <Ask title="1 post didn't write" line="Thu 8:30 AM · Why we stopped saying “contract management”" primary={{ label: "Write it again" }} secondary={{ label: "Open the week", open: "week:failed-one" }} />, "stopped")], { open: ["week:failed-one"] }),
  S("plan-no-ideas", "L3 Plan the week", "Failed: couldn't find 4 good ideas", [li("I couldn't find 4 good ideas this week. Add your own, or read trending posts.", <Ask title="Find ideas" primary={{ label: "Read trending posts", price: "$0.003" }} secondary={{ label: "Add my own idea", open: "week" }} />, "stopped")]),
  S("plan-ai-not-connected", "L3 Plan the week", "AI not connected at Approve", [you("Approve the plan"), li(undefined, AiCard())]),

  // L4 write a post
  S("write-asked", "L4 Write a post", "Running: your AI is writing (post open)", [you("Write a post about our SOC 2"), li("Writing it as Sarah for Wed 8:30 AM.", WriteFlow(1, "Your AI is writing… 0:42"), "thinking")], { open: ["post:writing"], dark: true }),
  S("write-empty", "L4 Write a post", "Empty post: start typing or pick a start", [you("Write a post")], { open: ["post:empty"] }),
  S("write-loading", "L4 Write a post", "Loading: opening the post", [], { open: ["post:loading"] }),
  S("write-ready", "L4 Write a post", "Draft in LinkedIn's preview with checks", [li("Draft ready. Checks pass.", PostApprove(), "needs")], { open: ["post"], dark: true }),
  S("write-to-fix", "L4 Write a post", "Waiting on you: 2 to fix (Approve disabled)", [li("2 things to fix before it can go out.", PostApprove({ disabled: "Fix 2 things first" }), "needs")], { open: ["post:tofix"] }),
  S("write-edited", "L4 Write a post", "Free-word change: Your AI changed it · Undo", [you("Shorter, end on the demo link"), li("Done. Shorter, ending on the demo link.")], { open: ["post:edited"] }),
  S("write-editing", "L4 Write a post", "Editing in place (typing wins over the AI)", [], { open: ["post:edit"] }),
  S("write-timeout", "L4 Write a post", "Failed: AI timeout", [li("Your AI didn't answer in 5 minutes. Nothing was lost.", WriteFlow(1, "Your AI didn't answer in 5 minutes", true), "stopped")], { open: ["post:silent"] }),
  S("write-unreadable", "L4 Write a post", "Failed: start page unreadable", [you("Write a post from fernway.io/security"), li("I couldn't open fernway.io/security. Paste the text, or try again.", <Ask title="Couldn't open the page" primary={{ label: "Try again" }} secondary={{ label: "Paste the text", open: "post:empty" }} />, "stopped")]),
  S("write-ai-not-connected", "L4 Write a post", "AI not connected (typing your own still works)", [you("Write a post about our SOC 2"), li(undefined, AiCard("this post"))], { open: ["post:empty"] }),
  S("write-waiting-marcus", "L4 Write a post", "Waiting on Marcus's edits", [li(undefined, <Ask title="Marcus is editing: Clause library tips" state="waiting" waitingOn="Waiting for Marcus's edits since 2:10 PM" primary={{ label: "Open" }} teammate />, "waiting")], { open: ["post:waiting"] }),
  S("write-talk", "L4 Write a post", "Turn a talk into posts: 7 found, ticked", [you("Turn our webinar into posts"), li("Your AI found 7 posts in the talk. Untick any you don't want.", <Ask title="7 posts from “Renewals without surprises”" primary={{ label: "Add 6 posts to drafts", result: "Added 6 posts to drafts from Tue Dec 15" }} secondary={{ label: "Open", open: "talk" }} />)], { open: ["talk"] }),
  S("write-release", "L4 Write a post", "Release notes → a post and a newsletter section", [you("Turn our release notes into a post"), li("Here's the post. Want a newsletter section too?", <Ask title="Q4 release in 3 lines" line="Clause search, renewal emails, SOC 2 report." primary={{ label: "Open the post", open: "post" }} secondary={{ label: "Add a newsletter section", result: "Added to issue #8's plan" }} />)]),

  // L5 approve and post
  S("approve-post", "L5 Approve and post", "Waiting on you: Post on LinkedIn · Wed 8:30 AM", [li(undefined, PostApprove(), "needs")], { dark: true }),
  S("approve-group", "L5 Approve and post", "Approve 4 posts (undo 10 s)", [li(undefined, Group4(), "needs")]),
  S("approve-huge", "L5 Approve and post", "Approve 12 posts: 3 previews + 9 in the Week", [li(undefined, Group4({ n: 12 }), "needs")]),
  S("posting-now", "L5 Approve and post", "Running: Posting now…", [li(undefined, <Card title="Posting now…"><Progress line="Posting as Sarah · usually under 30 seconds" value={1} max={2} /></Card>, "thinking")]),
  S("posted", "L5 Approve and post", "Done: Posted · See it on LinkedIn", [li("Posted Tue 8:31 AM.", <Card title="Posted · Why clause libraries go stale"><Done>Posted Tue Dec 1, 8:31 AM · as Sarah</Done><div className="pt-2"><Primary label="See it on LinkedIn" variant="secondary" href="https://www.linkedin.com" /></div></Card>, "done")], { open: ["post:posted"] }),
  S("failed-refused", "L5 Approve and post", "Failed: LinkedIn refused (real reason stored)", [li(undefined, <StopCard job="posting “SOC 2 in a day”" reason="LinkedIn said the picture is too large (over 5 MB)." fix="Post again" alt="Change the picture" />, "stopped")], { open: ["post:failed"] }),
  S("failed-signed-out", "L5 Approve and post", "Failed: sign-in ran out (post held)", [li(undefined, SignedOut(), "stopped")], { open: ["post:held"] }),
  S("missed-time", "L5 Approve and post", "Failed: more than 3 h late → Pick a new time", [li(undefined, <Ask title="This post missed its time (Tue 8:30 AM)" line="LinkedIn was down for 4 hours. I didn't post it late without asking." primary={{ label: "Pick a new time" }} secondary={{ label: "Post now" }} />, "stopped")], { open: ["post:missed"] }),
  S("blocked", "L5 Approve and post", "Blocked: fill [NEED: customer count] first", [li(undefined, PostApprove({ disabled: "Fill [NEED: customer count] first" }), "needs")], { open: ["post:blocked"] }),
  S("company-page", "L5 Approve and post", "You post this: company page (Copy text · I posted it)", [li(undefined, <Ask title="You post this one · Fernway page" line="LinkedIn doesn't let apps post on company pages." primary={{ label: "Copy text", result: "Copied · paste it on the Fernway page" }} secondary={{ label: "Download picture" }} third={{ label: "I posted it", result: "Marked posted" }} />, "needs")], { open: ["post:page"] }),
  S("poll", "L5 Approve and post", "Poll: ready for you to post", [li(undefined, <Ask title="You post this one · Marcus's poll" line="LinkedIn doesn't let apps post polls. Copy it into LinkedIn as Marcus." primary={{ label: "Copy text" }} third={{ label: "I posted it", result: "Marked posted" }} />, "needs")], { open: ["post:poll"] }),
  S("post-now", "L5 Approve and post", "Post now: always a confirm card", [you("Post it now"), li(undefined, <Ask title="Post now as Sarah?" line="It goes out on LinkedIn right away. LinkedIn posts can't be truly undone once seen." primary={{ label: "Post now", result: "Posting now…" }} secondary={{ label: "Keep Wed 8:30 AM" }} />)]),
  S("marcus-approves", "L5 Approve and post", "Marcus's post: Ask Marcus to approve", [li("Marcus's posts go out as Marcus, so he approves them.", PostApprove({ marcus: true }))], { open: ["post:marcus"] }),

  // L6 find what to post about
  S("trending-topics", "L6 Find what to post about", "Empty: pick topics", [you("What's trending?"), li(undefined, <PickOne title="Pick up to 5 topics" line="Suggested from fernway.io and your keyword plan." options={[{ label: "contract AI" }, { label: "CLM" }, { label: "legal ops" }, { label: "procurement" }]} />)], { open: ["trending:topics"] }),
  S("trending-ask", "L6 Find what to post about", "Decision: Read trending posts · $0.009", [you("What's trending in contract AI?"), li(undefined, TrendingAsk())]),
  S("trending-loading", "L6 Find what to post about", "Loading: reading LinkedIn and X", [li(undefined, <FlowCard name="Find what to post about" steps={flow("trending").steps} at={1} line="Reading 3 topics · 1 of 3…" />, "thinking")], { open: ["trending:loading"] }),
  S("trending", "L6 Find what to post about", "Trending posts artifact", [li("Found 42 posts. 2 talking points are on X but not yet on LinkedIn.", undefined, "done")], { open: ["trending"], dark: true }),
  S("trending-x", "L6 Find what to post about", "Trending large view: masonry feed", [], { open: ["trending"], x: true }),
  S("trending-schedule", "L6 Find what to post about", "Offer: every morning · $0.09 a month", [li(undefined, TrendingAsk("done")), li("Found 42 posts.", <Ask title="Read them every morning?" meta="$0.09 a month" line="Off until you say yes. You can pause or skip any morning." primary={{ label: "Turn on every morning", result: "On · every morning 7:00 AM" }} third={{ label: "Not now" }} />)]),
  S("talking-points", "L6 Find what to post about", "Waiting on you: 6 talking points → Write the post", [li("6 talking points on contract AI.", <Ask title="6 talking points on contract AI" primary={{ label: "Write the post", open: "post:writing" }} secondary={{ label: "Open talking points", open: "points" }} />, "needs")], { open: ["points"] }),
  S("trending-source-down", "L6 Find what to post about", "Failed: LinkedIn search timed out (X shown)", [li("LinkedIn posts didn't load (the search tool timed out). X posts are here.", <Ask title="Try LinkedIn again" primary={{ label: "Try LinkedIn again", price: "$0.003" }} />, "stopped")], { open: ["trending:source-down"] }),
  S("trending-too-few", "L6 Find what to post about", "Failed: too few posts", [li("Only 2 posts this week on “clause library”. Try a wider topic.", undefined, "stopped")], { open: ["trending:few"] }),
  S("trending-no-ai", "L6 Find what to post about", "AI not connected: posts shown, no talking points", [], { open: ["points:noai"] }),
  S("trending-huge", "L6 Find what to post about", "Huge: 30 then Show 30 more", [], { open: ["trending:huge"] }),

  // L7 comments
  S("comments-ready", "L7 Comment and reply", "Waiting on you: 8 posts worth a comment", [li(undefined, <Ask title="8 posts worth a comment today" primary={{ label: "Open comments", open: "comments" }} />, "needs")]),
  S("comments", "L7 Comment and reply", "Comments: Comment today", [], { open: ["comments"], dark: true }),
  S("comments-replies", "L7 Comment and reply", "Comments: Replies on your posts", [], { open: ["comments:replies"] }),
  S("comments-watch", "L7 Comment and reply", "Comments: People you watch", [], { open: ["comments:watch"] }),
  S("comments-running", "L7 Comment and reply", "Running: drafting comments 5 of 8", [li(undefined, <FlowCard name="Comment today" steps={flow("comment").steps} at={1} line="Drafting comments · 5 of 8…" />, "thinking")], { open: ["comments:loading"] }),
  S("comments-empty", "L7 Comment and reply", "Empty: read trending posts first", [], { open: ["comments:empty"] }),
  S("comments-done", "L7 Comment and reply", "Done for today", [li("Done for today: 3 commented, 1 skipped.", undefined, "done")], { open: ["comments:done"] }),
  S("comments-ai-failed", "L7 Comment and reply", "Failed: comments didn't draft", [li(undefined, <StopCard job="today's comments" reason="Comments didn't draft (your AI didn't answer)." fix="Pick again" />, "stopped")], { open: ["comments:ai-failed"] }),
  S("comments-watch-wallet", "L7 Comment and reply", "Wallet empty: watching paused", [li(undefined, <StopCard job="watching 6 people" reason="Not enough in your wallet · watching paused." fix="Add money" need="$0.012" have="$0.00" />, "stopped")], { open: ["comments:watch-wallet"] }),
  S("comments-no-ai", "L7 Comment and reply", "AI not connected: posts listed, no drafts", [li(undefined, AiCard("today's comments"))]),

  // L8 / L9 results and questions
  S("results-unavailable", "L8 What's working", "Not available yet: posts with links, no invented numbers", [you("How did my posts do?"), li("Post numbers need LinkedIn's permission we're still waiting on. Your posts and links are here.")], { open: ["results:unavailable"] }),
  S("results", "L8 What's working", "How my posts did (once LinkedIn shares numbers)", [li("Your Nov 18 carousel did 3× your average.", <Ask title="Worth posting again" line="5 clauses to check before a contract renews · 6,920 impressions" primary={{ label: "Post a new version", open: "post:carousel" }} />, "needs")], { open: ["results"], dark: true }),
  S("results-x", "L8 What's working", "How my posts did: full table", [], { open: ["results"], x: true }),
  S("results-empty", "L8 What's working", "Empty: no posts yet", [], { open: ["results:empty"] }),
  S("results-loading", "L8 What's working", "Loading: chart skeleton", [], { open: ["results:loading"] }),
  S("results-failed", "L8 What's working", "Failed: stats didn't load", [], { open: ["results:failed"] }),
  S("review-running", "L8 What's working", "Running: reviewing your last 8 weeks", [you("Review my last 8 weeks"), li(undefined, <Card title="Reviewing your last 8 weeks…"><Progress line="Your AI is reading 16 posts and their comments" value={5} max={16} /></Card>, "thinking")]),
  S("review-done", "L8 What's working", "Done: what worked · 3 changes for next month", [li("What worked, and 3 changes for next month (saved; the Chief of staff reads it on Monday).", <Card title="Your last 8 weeks"><ul className="flex list-disc flex-col gap-1 ps-5 text-body-regular text-text-secondary"><li>Checklists and carousels got 3× the saves of text posts.</li><li>Tuesday 8:30 AM beat Thursday by 40% on comments.</li><li>Posts that named a customer got the most profile views.</li></ul><p className="pt-2 text-body-medium text-text-primary">Next month: 2 carousels a month · move Thursday to Wednesday · one customer story a week.</p><div className="pt-2"><UseInPlan /></div></Card>, "done")]),
  S("ask-free", "L9 Ask about LinkedIn", "Free question: your AI answers with our numbers + 2 buttons", [you("Why did my Thursday posts do worse?")].concat(linkedinRoute("why did my thursday posts do worse?"))),
  S("ask-no-ai", "L9 Ask about LinkedIn", "AI not connected: free questions", [you("Why did my Thursday posts do worse?"), li("Connect your AI to ask free questions. These are closest:", <AiConnect title="Connect your AI to ask free questions" later="Free questions waiting for your AI" />)]),

  // T data tools
  S("tool-card", "T Data tools", "Data tool card: LinkedIn post search · $0.003", [you("Find LinkedIn posts about clause libraries"), li(undefined, <ToolCard />)]),
  S("tool-results", "T Data tools", "Data tool results table", [li("Found 18 posts.", undefined, "done")], { open: ["tool"] }),
  S("tool-backup", "T Data tools", "Failed provider + backup with each cost", [li("The first search failed ($0.00); the backup found 18 posts ($0.004).", undefined, "done")], { open: ["tool:backup"] }),
  S("carousel-spend", "Make a carousel (Creatives makes it)", "Spend card: 10-slide carousel · $0.28", [you("Make a carousel"), ...[li("Creatives makes the slides in your main style (Fernway navy). Here's the price first.", <Spend title="Make a 10-slide carousel · 5 clauses to check before a contract renews" price="$0.28" line="Your AI writes the words; the slides are drawn and checked. Usually 10–15 minutes; you can leave." primary="Make the carousel" running="Making slide 4 of 10 · about 8 min left" />)]]),
  S("infographic-spend", "Make a carousel (Creatives makes it)", "Infographic from LinkedIn: made by Creatives, posted by LinkedIn", [you("Make an infographic for a post"), li("Creatives makes it in your main style (Fernway navy); I post it with Tuesday's post.", <Spend title="Make an infographic · 5 clauses to check before a contract renews" price="$0.06" line="Your AI writes the words; the picture is drawn and checked, then attached to the post for your approval." primary="Make the infographic" running="Creatives is drawing it · about 2 min" />)]),
  S("engagers-list", "L8 What's working", "Turn engagers into a list (opens it in the Library)", [li("88 people engaged with “Our SOC 2 report is out”. The list is in the Library; Outbound and ABM can use it.", undefined, "done")], { open: ["library:li-engagers-soc2"], x: true }),
  S("carousel-ready", "Make a carousel (Creatives makes it)", "Slides attached to the post", [li("Slides are ready and attached to Tuesday's post.", <Ask title="5 clauses to check before a contract renews" meta="10 slides" primary={{ label: "Open the post", open: "post:carousel" }} secondary={{ label: "Open in Creatives", result: "Opens in Creatives" }}><SlideStrip size={96} max={5} /></Ask>, "needs")], { open: ["post:carousel"] }),
];

// The free-question answer, shared by route() and the ask-free scene.
function linkedinRoute(localT: string): MMsg[] { return linkedinSpec.route(localT) ?? []; }
linkedinSpec.scenes = SCENES;
export { PostCarousel };

// Shared patterns: Library items, tools and typed asks.
registerLinkedIn(FLOWS);
