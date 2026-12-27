// Contracts for LinkedIn, plus the shared media frame (app/agent/linkedin/_shared, used by LinkedIn, Newsletter,
// Creatives, PR & Media and Ads). Types augment contracts/shape.ts; the runtime list feeds check:contracts,
// check:data and -endpoint-list.md.
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { AdSpec, SlideSpec } from "@/app/agent/linkedin/_shared/visuals";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

/* ------------------------------------------------------------------ shared by the five media agents */

/** One work row (Work panel, Waiting-on-you card, the agents list's needs count). */
export type MediaWorkRow = {
  id: string; group: "needs" | "running" | "waiting" | "scheduled" | "done"; title: string; sub?: string;
  primary?: { label: string; price?: string; open?: string }; secondary?: { label: string; price?: string; open?: string };
  urgent?: boolean; who?: string; progress?: [number, number];
};
/** `<agent>.home`: the agent's work and its counts (the one source of "needs you"). Each media agent serves one. */
export type MediaHomeView = Page<{ needs: number; running: number; waiting: number; scheduled: number; done: number; total: number }, MediaWorkRow>;
/** `<agent>.profile`: what the agent does, its budget, tools and schedules (the profile in the right panel). */
export type MediaProfileView = Page<{ profile: ProfileSpec }>;
/** `<agent>.post` things and similar: a piece of written text by id. */
export type TextThing = Page<{ text: string }>;
/** The demo carousel and ads shown in previews (posts, Creatives, Ads). */
export type MediaSamplesView = Page<{ deck: SlideSpec[]; ads: AdSpec[] }>;

/* ------------------------------------------------------------------ LinkedIn */

export type LinkedInWho = "sarah" | "marcus" | "page";
export type LinkedInPostStatus = "Planned" | "Writing" | "To approve" | "Scheduled" | "Posted" | "Failed" | "You post this" | "Held" | "Didn't write";
export type LinkedInWeekPost = { id: string; day: string; date: string; time: string; who: LinkedInWho; whoName: string; format: "Text" | "Picture" | "Carousel" | "Poll"; title: string; status: LinkedInPostStatus; why: string };
export type LinkedInPostResult = { t: string; d: string; impressions: number; reactions: number; comments: number; clicks: number; x3?: boolean };
export type LinkedInTrend = { id: string; who: string; role: string; photo: string; where: "LinkedIn" | "X"; topic: string; snippet: string; per1k: number; reactions: number; age: string };
export type LinkedInPick = { kind: "pick"; id: string; who: string; role: string; photo: string; snippet: string; draft: string; why: string };
export type LinkedInReply = { kind: "reply"; id: string; who: string; photo: string; on: string; text: string; draft: string };

export type LinkedInWeekView = Page<{
  total: number; toApprove: number; held: number; youPost: number;
  /** "Tue Dec 8, 8:30 AM" of the next post that will go out. */
  nextWhen: string | null;
  /** The two weeks shown, [day, date]. */
  days: [string, string][];
  /** The posts in next week's plan (the plan card). */
  planIds: string[];
}, LinkedInWeekPost>;

export type LinkedInResultsView = Page<{
  weeks: string[]; impressions: number[]; followers: number[];
  impressionsNow: number; impressionsChange: number; followersNow: number; followersNew: number;
  posted: number; impressionsTotal: number; commentsTotal: number; reactionsPerPost: number; commentsPerPost: number;
  best: string | null;
  profileViews: number;
}, LinkedInPostResult>;

export type LinkedInTrendsView = Page<{ total: number; topics: string[] }, LinkedInTrend>;
export type LinkedInPointsView = Page<{ total: number }, { text: string; xOnly?: boolean }>;
export type LinkedInCommentsView = Page<{ picks: number; replies: number; total: number }, LinkedInPick | LinkedInReply>;
export type LinkedInTalkView = Page<{ total: number; on: number }, { t: string; on: boolean }>;

declare module "./shape" {
  interface ViewContracts {
    "linkedin.home": MediaHomeView;
    "linkedin.profile": MediaProfileView;
    "linkedin.week": LinkedInWeekView;
    "linkedin.results": LinkedInResultsView;
    "linkedin.trends": LinkedInTrendsView;
    "linkedin.points": LinkedInPointsView;
    "linkedin.comments": LinkedInCommentsView;
    "linkedin.talk": LinkedInTalkView;
  }
  interface ThingContracts {
    /** A written post by id: soc2 · soc2-tofix · carousel · marcus · poll · page. */
    "linkedin.post": TextThing;
  }
  interface ListContracts {
    "linkedin.libraryPosts": TablePage;
    "linkedin.engagers": TablePage;
  }
  interface ActionContracts {
    "linkedin.planWeek": Action<{ voice?: { about: string; audience: string; tone: string; pillars: string[] } }, { jobId: string | null }>;
    "linkedin.writePost": Action<{ id?: string; about?: string }, { jobId: string | null }>;
    "linkedin.postSearch": Action<Record<string, string>, TablePage>;
    /** The poster's yes: a post waiting for approval is scheduled. */
    "linkedin.approvePost": Action<{ id: string }, { ok: true; status: string }>;
    /** Post the scheduled posts that are due (also every 15 minutes), through the company's LinkedIn connection. */
    "linkedin.publishDue": Action<Record<string, never>, { jobId: string | null }>;
    /** The post editor: save a post's text. */
    "linkedin.savePost": Action<{ id: string; text: string }, { ok: true }>;
  }
}

export const linkedinContracts: AreaContracts = {
  area: "linkedin",
  views: {
    "linkedin.home": { summary: ["needs", "running", "waiting", "scheduled", "done", "total"], note: "Work rows and counts (agents list, Waiting on you, Work panel)" },
    "linkedin.profile": { summary: ["profile"], note: "Profile in the right panel" },
    "linkedin.week": { summary: ["total", "toApprove", "held", "youPost", "nextWhen", "days", "planIds"], note: "Calendar view, the Week panel, the plan card" },
    "linkedin.results": { summary: ["weeks", "impressions", "followers", "impressionsNow", "impressionsChange", "followersNow", "followersNew", "posted", "impressionsTotal", "commentsTotal", "reactionsPerPost", "commentsPerPost", "best", "profileViews"], note: "Posts and Results views, the results panel" },
    "linkedin.trends": { summary: ["total", "topics"], note: "Trending posts panel" },
    "linkedin.points": { summary: ["total"], note: "Talking points panel" },
    "linkedin.comments": { summary: ["picks", "replies", "total"], note: "Comments view and panel" },
    "linkedin.talk": { summary: ["total", "on"], note: "Turn a talk into posts" },
  },
  things: { "linkedin.post": { summary: ["text"], note: "A post's text (soc2, soc2-tofix, carousel, marcus, poll, page)", sample: "soc2" } },
  lists: {
    "linkedin.libraryPosts": { summary: ["name", "noun", "total", "columns"], note: "Library › Posts" },
    "linkedin.engagers": { summary: ["name", "noun", "total", "columns"], note: "Library › Lists: engagers of a post" },
  },
  actions: { "linkedin.planWeek": { note: "Plan next week's posts with the company AI: a job" }, "linkedin.writePost": { note: "Write one post with the company AI: a job", sample: { about: "Our new pricing" } },
    "linkedin.postSearch": { price: "$0.003 a search", note: "Flows › Tools › LinkedIn post search" },
    "linkedin.approvePost": { note: "Approve a post (the poster's yes)" },
    "linkedin.publishDue": { note: "Post the scheduled posts that are due" },
    "linkedin.savePost": { note: "Save a post's text" },
  },
};
