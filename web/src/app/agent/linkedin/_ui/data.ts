// @demo-data
import type { MediaWorkRow } from "@/contracts/linkedin";
// LinkedIn demo data (Fernway, made up). Today is Sun Dec 6, 2026; next week is Mon Dec 7 – Sun Dec 13.
// Sarah Kim (Head of Marketing, the signed-in owner) posts as herself, Marcus Reed (sales rep) posts Thursdays, the Fernway company
// page is posted by hand ("You post this": LinkedIn doesn't let apps post on company pages).

export type Who = "sarah" | "marcus" | "page";
export type PostStatus = "Planned" | "Writing" | "To approve" | "Scheduled" | "Posted" | "Failed" | "You post this" | "Held" | "Didn't write";
export type WeekPost = { id: string; day: string; date: string; time: string; who: Who; format: "Text" | "Picture" | "Carousel" | "Poll"; title: string; status: PostStatus; why: string };

export const WHO_NAME: Record<Who, string> = { sarah: "Sarah", marcus: "Marcus", page: "Fernway page" };

export const DAYS = [
  ["Mon", "Dec 7"], ["Tue", "Dec 8"], ["Wed", "Dec 9"], ["Thu", "Dec 10"], ["Fri", "Dec 11"], ["Sat", "Dec 12"], ["Sun", "Dec 13"],
  ["Mon", "Dec 14"], ["Tue", "Dec 15"], ["Wed", "Dec 16"], ["Thu", "Dec 17"], ["Fri", "Dec 18"], ["Sat", "Dec 19"], ["Sun", "Dec 20"],
] as const;

export const WEEK: WeekPost[] = [
  { id: "p0", day: "Mon", date: "Dec 7", time: "8:30 AM", who: "sarah", format: "Text", title: "Our Q4 release in 3 lines", status: "Held", why: "From your release notes, Dec 3" },
  { id: "p1", day: "Tue", date: "Dec 8", time: "8:30 AM", who: "sarah", format: "Carousel", title: "5 clauses to check before a contract renews", why: "Checklist posts get 3× the usual saves (Knowledge)", status: "Planned" },
  { id: "p2", day: "Wed", date: "Dec 9", time: "8:30 AM", who: "sarah", format: "Picture", title: "SOC 2 in a day: what we learned", why: "You asked on Fri", status: "To approve" },
  { id: "p3", day: "Thu", date: "Dec 10", time: "8:30 AM", who: "sarah", format: "Text", title: "Why we stopped saying “contract management”", why: "Your Dec 4 article", status: "Planned" },
  { id: "p4", day: "Thu", date: "Dec 10", time: "10:00 AM", who: "marcus", format: "Text", title: "Clause library tips from 40 sales calls", why: "Marcus's notes", status: "Held" },
  { id: "p5", day: "Thu", date: "Dec 10", time: "1:00 PM", who: "marcus", format: "Poll", title: "How far ahead do you review renewals?", why: "Trending on X, not yet on LinkedIn", status: "Planned" },
  { id: "p6", day: "Fri", date: "Dec 11", time: "9:00 AM", who: "page", format: "Picture", title: "Brightwell Legal: 0 missed renewals", why: "Your customer story", status: "You post this" },
  { id: "p7", day: "Tue", date: "Dec 15", time: "8:30 AM", who: "sarah", format: "Text", title: "The renewal call nobody wants to make", why: "Idea", status: "Planned" },
  { id: "p8", day: "Thu", date: "Dec 17", time: "8:30 AM", who: "sarah", format: "Carousel", title: "Clause library: what to keep, what to drop", why: "Idea", status: "Planned" },
];

/** The four rows of next week's plan (review 1). */
export const PLAN = WEEK.filter((p) => ["p1", "p3", "p5", "p6"].includes(p.id));

export const SOC2_POST = `We passed SOC 2 Type II last month. The audit took one day of our team's time, not a quarter.

Here's what made the difference:

1. Every contract and DPA already lived in one place. The auditor asked for 38 documents; we sent one link.
2. Each clause had a named owner. When they asked who approves data terms, the answer was in the record.
3. Renewal dates were tracked, so no vendor agreement had quietly lapsed.

If your team starts SOC 2 next year, start with your contracts. It's the part auditors read most closely.

The checklist we used is on our blog: fernway.io/blog/soc2-contracts`;

export const SOC2_TOFIX = `We passed SOC 2 Type II last month, and honestly the thing everyone warned us about, the evidence hunt across shared drives, inboxes and old vendor portals that usually eats a whole quarter of a small team's time, took us one day.

[NEED: customer count] teams already run their contracts this way.

1. Every contract and DPA already lived in one place.
2. Each clause had a named owner.
3. Renewal dates were tracked.

The checklist we used: fernway.io/blog/soc2-contracts`;

export const CAROUSEL_POST = `Most missed renewals aren't a legal problem. They're a calendar problem.

Before any contract renews, we check five clauses. It takes 20 minutes and it's saved our customers from every surprise renewal this year.

The checklist is in the slides. Keep it for your next renewal.`;

export const MARCUS_POST = `I've been on 40 sales calls this quarter where a clause library came up.

The teams that love theirs do one thing: they delete clauses. Every quarter. If nobody has used it in a year, it goes.

Three more things they do 👇`;

export type Trend = { id: string; who: string; role: string; photo: string; where: "LinkedIn" | "X"; topic: string; snippet: string; per1k: number; reactions: number; age: string };
export const TRENDS: Trend[] = [
  { id: "t1", who: "Nina Raman", role: "GC at a Series C fintech", photo: "/lp-photos/p-rachel-kim-600.webp", where: "LinkedIn", topic: "contract AI", snippet: "We let an AI redline our NDAs for a month. Here's what it caught that we didn't, and the one clause it got badly wrong.", per1k: 41, reactions: 2140, age: "3 days" },
  { id: "t2", who: "Tom Becker", role: "Legal ops lead", photo: "/lp-photos/p-mark-delaney-600.webp", where: "LinkedIn", topic: "legal ops", snippet: "Legal ops isn't a cost center. Last year we gave sales back 600 hours by fixing one intake form.", per1k: 33, reactions: 1680, age: "5 days" },
  { id: "t3", who: "Jen Walsh", role: "Procurement director", photo: "/lp-photos/p-jennifer-walsh-600.webp", where: "X", topic: "procurement", snippet: "Hot take: auto-renewal clauses should need a second signature. Nobody reads them at signing.", per1k: 28, reactions: 412, age: "1 day" },
  { id: "t4", who: "Chris Taylor", role: "CLM consultant", photo: "/lp-photos/p-chris-taylor-600.webp", where: "LinkedIn", topic: "CLM", snippet: "Every CLM rollout I've seen fail had the same problem: they migrated every contract instead of the 200 that matter.", per1k: 26, reactions: 960, age: "4 days" },
  { id: "t5", who: "Lauren Price", role: "Deputy GC", photo: "/lp-photos/p-lauren-price-600.webp", where: "X", topic: "contract AI", snippet: "The EU AI Act will land on procurement desks before legal. Vendor questionnaires are about to triple.", per1k: 22, reactions: 318, age: "2 days" },
  { id: "t6", who: "David Morales", role: "COO at a 200-person agency", photo: "/lp-photos/p-david-morales-600.webp", where: "LinkedIn", topic: "legal ops", snippet: "We found $84K of software renewing for tools nobody used. The fix was a spreadsheet and one owner per contract.", per1k: 19, reactions: 740, age: "6 days" },
];

export const POINTS: { text: string; xOnly?: boolean }[] = [
  { text: "Auto-renewal clauses deserve a second signature: nobody reads them at signing" , xOnly: true },
  { text: "The EU AI Act reaches procurement before legal: vendor questionnaires are about to triple", xOnly: true },
  { text: "AI redlining catches the boring misses (dates, caps), not the judgment calls" },
  { text: "CLM rollouts fail when they migrate everything; start with the 200 contracts that matter" },
  { text: "A named owner per contract beats any tool for catching renewals" },
  { text: "Legal ops wins are measured in sales hours given back" },
];

export type Pick = { id: string; who: string; role: string; photo: string; snippet: string; draft: string; why: string };
export const PICKS: Pick[] = [
  { id: "c1", who: "Nina Raman", role: "GC at a Series C fintech", photo: "/lp-photos/p-rachel-kim-600.webp", snippet: "We let an AI redline our NDAs for a month…", draft: "The date and cap misses are exactly where we see AI help most too. Curious which clause it got wrong: was it a judgment call or a missing fact?", why: "Your buyer · 2,140 reactions" },
  { id: "c2", who: "Tom Becker", role: "Legal ops lead", photo: "/lp-photos/p-mark-delaney-600.webp", snippet: "Legal ops isn't a cost center…", draft: "600 hours from one intake form is a great number to take to a CFO. Did you measure it from tickets or from sales' calendar?", why: "Talks about your topic weekly" },
  { id: "c3", who: "David Morales", role: "COO at a 200-person agency", photo: "/lp-photos/p-david-morales-600.webp", snippet: "We found $84K of software renewing…", draft: "One owner per contract is the whole trick. We see the same: the spreadsheet works once someone's name is on each row.", why: "Matches your ICP: ops leads at agencies" },
  { id: "c4", who: "Chris Taylor", role: "CLM consultant", photo: "/lp-photos/p-chris-taylor-600.webp", snippet: "Every CLM rollout I've seen fail…", draft: "Agree on the 200. We ask teams to start with whatever renews in the next 90 days; it picks the right contracts by itself.", why: "960 reactions · your topic" },
];

export const REPLIES: { id: string; who: string; photo: string; on: string; text: string; draft: string }[] = [
  { id: "r1", who: "Lena Ortiz", photo: "/lp-photos/p-lena-ortiz-600.webp", on: "Why clause libraries go stale", text: "How often do you recommend reviewing the library?", draft: "Quarterly works for most teams our size. Anything unused for a year goes; anything edited three times gets a new standard version." },
  { id: "r2", who: "Sam Kim", photo: "/lp-photos/p-jordan-kim-600.webp", on: "Our SOC 2 report is out", text: "Congrats! Did you use a template for the DPA inventory?", draft: "Thanks Sam. We started from our own contract list and added an owner column; happy to share the sheet." },
];

export const RESULTS = {
  weeks: ["Sep 21", "Sep 28", "Oct 5", "Oct 12", "Oct 19", "Oct 26", "Nov 2", "Nov 9", "Nov 16", "Nov 23", "Nov 30", "Dec 6"],
  impressions: [2100, 2600, 2300, 3100, 2800, 3600, 3300, 4100, 6900, 4300, 4600, 4820],
  followers: [1180, 1196, 1210, 1231, 1248, 1270, 1288, 1312, 1371, 1390, 1408, 1426],
  posts: [
    { t: "5 clauses to check before a contract renews", d: "Nov 18", impressions: 6920, reactions: 214, comments: 38, clicks: 92, x3: true },
    { t: "Our SOC 2 report is out", d: "Dec 3", impressions: 2410, reactions: 88, comments: 14, clicks: 31 },
    { t: "Why clause libraries go stale", d: "Dec 1", impressions: 2180, reactions: 71, comments: 22, clicks: 18 },
    { t: "3 questions before a renewal call (Marcus)", d: "Dec 3", impressions: 1340, reactions: 46, comments: 9, clicks: 12 },
    { t: "What a DPA inventory looks like", d: "Nov 26", impressions: 1910, reactions: 52, comments: 7, clicks: 24 },
    { t: "We hired our first legal ops lead", d: "Nov 20", impressions: 3020, reactions: 133, comments: 41, clicks: 9 },
  ],
};

export const TALK_POSTS = [
  { t: "The three clauses we check on every renewal", on: true },
  { t: "Why our first CLM rollout failed (and what we changed)", on: true },
  { t: "A named owner beats a reminder email", on: true },
  { t: "What auditors actually read in your contracts", on: true },
  { t: "The 90-day renewal list, explained in one picture", on: true },
  { t: "Questions from the audience: AI redlining", on: false },
  { t: "Our pricing for small legal teams", on: true },
];

/** This agent's Work rows (needs you, running, waiting, scheduled, done): the one source of its "needs you" count. */
export const WORK: MediaWorkRow[] = [
  { id: "n1", group: "needs", urgent: true, title: "Reconnect LinkedIn", sub: "Signed out Dec 4 · 2 posts held", primary: { label: "Reconnect LinkedIn" } },
  { id: "n2", group: "needs", title: "Approve next week · 4 posts", sub: "Sarah 2, Marcus 1, Fernway page 1 · they post once LinkedIn is reconnected", primary: { label: "Approve the plan", open: "week" } },
  { id: "n3", group: "needs", title: "Approve the post “SOC 2 in a day”", sub: "Posts as Sarah once you approve and LinkedIn is reconnected", primary: { label: "Review post", open: "post" } },
  { id: "r1", group: "running", title: "Drafting today's comments", sub: "5 of 8 · started 2 min ago", progress: [5, 8] },
  { id: "w1", group: "waiting", who: "Marcus", title: "Marcus's edits: Clause library tips", sub: "Waiting for Marcus since Fri 2:10 PM · reminded today 9:00" },
  { id: "s1", group: "scheduled", title: "Post: Clause library tips", sub: "Thu Dec 10, 10:00 AM · held: LinkedIn signed out" },
  { id: "s2", group: "scheduled", title: "Plan next week", sub: "Fridays 8:00 AM", primary: { label: "Run now" } },
  { id: "s3", group: "scheduled", title: "Trending posts every morning", sub: "Off · $0.09 a month", primary: { label: "Turn on" } },
  { id: "d1", group: "done", title: "Posted: Our SOC 2 report is out", sub: "Thu Dec 3, 8:31 AM · Sarah" },
  { id: "d2", group: "done", title: "Posted: 3 questions before a renewal call", sub: "Thu Dec 3, 10:00 AM · Marcus" },
  { id: "d3", group: "done", title: "Posted: Why clause libraries go stale", sub: "Tue Dec 1, 8:31 AM · Sarah" },
];
