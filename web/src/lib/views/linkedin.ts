// Linkedin's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the
// pattern). Moved from lib/data/demo/linkedin.ts unchanged: the demo passes the fixtures, the server passes the company's
// warehouse records of the same names (pipeline/views/areas.ts).
import type { LinkedInWeekPost } from "@/contracts/linkedin";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { AreaDef, Toolkit } from "./toolkit";
import { mediaKit } from "./media";

// A planned post whose day has gone by didn't go out (the demo's LinkedIn is signed out): say so, never "Planned".
const pastDue = (date: string, status: string) => (/^(Planned|To approve)$/.test(status) && new Date(`${date}, ${new Date().getFullYear()} 23:59`).getTime() < Date.now() ? "Held" : status);

export type LinkedinFixtures = Pick<typeof import("@/app/agent/linkedin/_ui/data"), "CAROUSEL_POST" | "DAYS" | "MARCUS_POST" | "PICKS" | "POINTS" | "REPLIES" | "RESULTS" | "SOC2_POST" | "SOC2_TOFIX" | "TALK_POSTS" | "TRENDS" | "WEEK" | "WHO_NAME" | "WORK"> & { MEDIA_PROFILES: Record<string, ProfileSpec>; POST_TEXT?: Record<string, string> };

export function buildLinkedin(F: LinkedinFixtures, tk: Toolkit): AreaDef {
  const { CAROUSEL_POST, DAYS, MARCUS_POST, PICKS, POINTS, REPLIES, RESULTS, SOC2_POST, SOC2_TOFIX, TALK_POSTS, TRENDS, WEEK, WHO_NAME, WORK, MEDIA_PROFILES } = F;
  const { page } = tk;
  const { mediaHome, mediaProfile, col, tablePage } = mediaKit(tk, MEDIA_PROFILES);
/* ------------------------------------------------------------------ LinkedIn */

const week = (): LinkedInWeekPost[] => WEEK.map((p) => ({ ...p, whoName: WHO_NAME[p.who] }));
const sum = (xs: number[]) => xs.reduce((a, b) => a + b, 0);
const POSTS: Record<string, string> = {
  soc2: SOC2_POST, "soc2-tofix": SOC2_TOFIX, carousel: CAROUSEL_POST, marcus: MARCUS_POST,
  poll: "Quick one for legal and ops folks: how far ahead do you start a renewal review?",
  page: "Brightwell Legal had missed three renewals in a year. Three months after moving their contracts to Fernway: zero.\n\nTheir ops lead on what changed 👇 fernway.io/customers/brightwell",
};

  const def: AreaDef = {
  views: {
    "linkedin.home": () => mediaHome(WORK),
    "linkedin.profile": () => mediaProfile("linkedin"),
    "linkedin.week": () => {
      const rows = week();
      const st = (s: string) => rows.filter((r) => r.status === s).length;
      const next = rows.find((r) => !["Held", "Didn't write"].includes(r.status));
      return page({
        total: rows.length, toApprove: st("To approve"), held: st("Held"), youPost: st("You post this"),
        nextWhen: next ? `${next.day} ${next.date}, ${next.time}` : null,
        days: DAYS.map(([d, date]) => [d, date] as [string, string]),
        planIds: ["p1", "p3", "p5", "p6"],
      }, rows);
    },
    "linkedin.results": () => {
      const posts = RESULTS.posts;
      const imp = RESULTS.impressions, fol = RESULTS.followers;
      const best = [...posts].sort((a, b) => b.impressions - a.impressions)[0];
      return page({
        weeks: RESULTS.weeks, impressions: imp, followers: fol,
        impressionsNow: imp.at(-1)!, impressionsChange: Math.round(((imp.at(-1)! - imp.at(-2)!) / imp.at(-2)!) * 100),
        followersNow: fol.at(-1)!, followersNew: fol.at(-1)! - fol.at(-2)!,
        posted: posts.length, impressionsTotal: sum(posts.map((p) => p.impressions)), commentsTotal: sum(posts.map((p) => p.comments)),
        reactionsPerPost: Math.round(sum(posts.map((p) => p.reactions)) / Math.max(1, posts.length)),
        commentsPerPost: Math.round(sum(posts.map((p) => p.comments)) / Math.max(1, posts.length)),
        best: best?.t ?? null,
        profileViews: 212,
      }, posts);
    },
    "linkedin.trends": () => page({ total: TRENDS.length, topics: [...new Set(TRENDS.map((t) => t.topic))] }, TRENDS),
    "linkedin.points": () => page({ total: POINTS.length }, POINTS),
    "linkedin.comments": () => page({ picks: PICKS.length, replies: REPLIES.length, total: PICKS.length + REPLIES.length }, [
      ...PICKS.map((p) => ({ kind: "pick" as const, ...p })), ...REPLIES.map((r) => ({ kind: "reply" as const, ...r })),
    ]),
    "linkedin.talk": () => page({ total: TALK_POSTS.length, on: TALK_POSTS.filter((p) => p.on).length }, TALK_POSTS),
  },
  things: {
    "linkedin.post": (id) => page({ text: F.POST_TEXT?.[id] ?? POSTS[id] ?? "" }),
  },
  lists: {
    "linkedin.libraryPosts": () => tablePage("LinkedIn posts", ["post", "posts"], [col("title", "Post", "text", 320), col("who", "Posts as", "person", 140), col("when", "When", "text", 150), col("status", "Status", "pick", 130)],
      [...WEEK.map((p) => ({ title: p.title, who: WHO_NAME[p.who], when: `${p.day} ${p.date}, ${p.time}`, status: pastDue(p.date, p.status) })), ...RESULTS.posts.map((p) => ({ title: p.t, who: "Sarah", when: p.d, status: "Posted" }))]),
    "linkedin.engagers": () => tablePage("Engagers: Our SOC 2 report is out", ["person", "people"], [col("person", "Person", "person", 170), col("title", "Title", "text", 230), col("company", "Company", "text", 170), col("did", "Engaged", "pick", 110)],
      [["Nina Raman", "GC", "Lumen Pay", "Commented"], ["Tom Becker", "Legal ops lead", "Northwind", "Liked"], ["Jen Walsh", "Procurement director", "Acme Cloud", "Liked"], ["Chris Taylor", "CLM consultant", "Taylor Advisory", "Reposted"], ["Lauren Price", "Deputy GC", "Harbor Health", "Commented"], ["David Morales", "COO", "Brightline Agency", "Liked"]].map(([person, title, company, did]) => ({ person: person!, title: title!, company: company!, did: did! })), 88),
  },
  actions: {
    "linkedin.postSearch": (v) => tablePage(`Posts on ${v.topic}`, ["post", "posts"], [col("author", "Author", "person", 160), col("post", "Post", "text", 380), col("reactions", "Reactions", "number", 100, true), col("age", "Posted", "text", 90)],
      TRENDS.map((t) => ({ author: t.who, post: t.snippet, reactions: t.reactions, age: t.age }))),
  },
};
  return def;
}
