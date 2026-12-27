// @demo-data — made-up Fernway demo data for the shared frame (Phase A). Fernway sells contract software to US legal and ops teams.
// Phase B replaces each list with the real store / API; the shapes stay.
export type { AgentCard, BoardCard, Budget, Conn, Fact, Icp, Member, Run, Schedule, WorkGroup, WorkRow } from "@/contracts/frame";
import type { AgentCard, BoardCard, Budget, Conn, Fact, Icp, Member, Run, Schedule, WorkRow } from "@/contracts/frame";
import { agentWork } from "./sources";
import { walletOn } from "@/lib/mode";

export const ME = { id: "sarah", name: "Sarah Kim", first: "Sarah", email: "sarah@fernway.io", role: "Owner · Marketing" };
export const COMPANY = { name: "Fernway", site: "fernway.io", pitch: "Contract software for small legal and ops teams", market: "United States" };


/** Chief of staff's and Search's own Work rows. Every other agent's rows come from that agent's data (sources.ts). */
const ALL_WORK: WorkRow[] = [
  { id: "w2", agent: "chief", group: "needs", urgent: "money", title: "Add money to finish the keyword plan", sub: "Needs $0.20, you have $0.04 · it finishes once there's enough", primary: { label: "Add money" } },
  { id: "w3", agent: "chief", group: "needs", urgent: "reply", title: "Answer Marcus: more budget for Outbound", sub: "Asks $50 more for December", primary: { label: "Answer" } },
  { id: "sn1", agent: "search", group: "needs", title: "Add “Contract management for startups” to your plan", sub: "Added by you", primary: { label: "Add to plan" } },
  { id: "sn2", agent: "search", group: "needs", title: "Resume “Contract obligations tracking”", sub: "Nothing happens while it's paused", primary: { label: "Resume" } },
  { id: "sn3", agent: "search", group: "needs", title: "What does “CLM” mean here?", sub: "Nothing is written until you pick", primary: { label: "Pick the meaning" } },
  { id: "sn4", agent: "search", group: "needs", title: "Approve the outline for “Contract renewal checklist”", sub: "Your AI writes only after you approve it", primary: { label: "Approve the outline" } },
  { id: "sn5", agent: "search", group: "needs", title: "Read and approve the draft for “Clause library”", sub: "Nothing is published without your OK", primary: { label: "Review draft" } },
  { id: "sn6", agent: "search", group: "needs", title: "Read and approve the draft for “SaaS contracts”", sub: "Nothing is published without your OK", primary: { label: "Review draft" } },
  { id: "sn7", agent: "search", group: "needs", title: "Publish “Msa template” on your site and paste its link", sub: "We start tracking it once it's live", primary: { label: "Publish it on your site" } },
  { id: "w8", agent: "chief", group: "needs", title: "Back a move: Refresh the 3 pages losing clicks", sub: "From the Monday review", primary: { label: "Refresh them", price: "$0.12" } },
  { id: "gw2", agent: "search", group: "done", title: "Rolled back /clause-library on fernway.io: clicks fell 24%", sub: "Back to the version before · the change is saved" },
  { id: "gw1", agent: "search", group: "running", title: "Watching /renewal-tracking on fernway.io · day 9 of 28", sub: "Rolls back by itself if clicks fall 20% · clicks up 42% so far", progress: "9 of 28" },
  { id: "r2", agent: "search", group: "running", title: "Researching the top 10 for “contract renewal checklist”", sub: "started 2 min ago · $0.02 so far", progress: "6 of 10" },
  { id: "a2", agent: "search", group: "waiting", who: "Jordan", title: "Draft: Auto-renewal clauses", sub: "Sent to Jordan to check the sales facts · Wed" },
  { id: "s1", agent: "search", group: "scheduled", title: "Rank check", sub: "Mondays 6:00 · $0.08 a run" },
  { id: "s2", agent: "chief", group: "scheduled", title: "Weekly review", sub: "Mondays 8:00 New York" },
  { id: "d1", agent: "search", group: "done", title: "Published: Contract approval workflow", sub: "fernway.io/guides/contract-approval-workflow · Tue" },
];
/** No wallet (self-hosted): no "Add money" row. */
export const FRAME_WORK: WorkRow[] = walletOn() ? ALL_WORK : ALL_WORK.filter((w) => w.urgent !== "money");

let cache: WorkRow[] | null = null;
/** Every agent's Work: one source for "needs you" on every agent row, the Needs you card and Chief of staff's Work. */
export function allWork(): WorkRow[] {
  return (cache ??= [...FRAME_WORK, ...agentWork()]);
}

export const BOARD: BoardCard[] = [
  { id: "b1", agent: "search", col: "ideas", title: "Contract obligations tracking", price: "$0.04" },
  { id: "b2", agent: "linkedin", col: "ideas", title: "Carousel: 5 clauses to check before renewal" },
  { id: "b3", agent: "abm", col: "ideas", title: "Ad set for Evaluating stage" },
  { id: "b4", agent: "search", col: "planned", title: "Auto-renewal clauses", who: "Sarah", due: "Dec 9", price: "$0.04" },
  { id: "b5", agent: "newsletter", col: "planned", title: "Issue #8 of The Clause", who: "Sarah", due: "Dec 15" },
  { id: "b6", agent: "search", col: "progress", title: "Contract renewal checklist", due: "Dec 8" },
  { id: "b7", agent: "abm", col: "progress", title: "Score 60 target accounts", due: "Dec 6" },
  { id: "b8", agent: "search", col: "turn", title: "Clause library guide · approve the outline", who: "Sarah", due: "Today" },
  { id: "b9", agent: "creatives", col: "turn", title: "3 draft ads", who: "Sarah", due: "Today" },
  { id: "b10", agent: "search", col: "live", title: "Contract approval workflow", due: "Dec 2" },
  { id: "b11", agent: "newsletter", col: "live", title: "Issue #7 of The Clause", due: "Dec 1" },
];

export const RUNS: Run[] = [
  { id: "u1", what: "Rank check", agent: "search", when: "Mon 6:00", cost: "$0.08", tool: "DataForSEO", why: "Schedule" },
  { id: "u2", what: "Brief: Clause library guide", agent: "search", when: "Mon 9:12", cost: "$0.04", tool: "DataForSEO", why: "You asked" },
  { id: "u3", what: "Find 40 legal-ops people", agent: "outbound", when: "Tue 11:40", cost: "$4.00", tool: "Apollo", why: "Jordan asked" },
  { id: "u4", what: "Read 4 competitors", agent: "search", when: "Wed 7:00", cost: "$0.88", tool: "DataForSEO", why: "Schedule", failed: "Ahrefs didn't answer ($0.00), DataForSEO backup worked ($0.88)" },
  { id: "u5", what: "Score 60 target accounts", agent: "abm", when: "Thu 8:00", cost: "$0.42", tool: "Clearbit", why: "Schedule" },
  { id: "u6", what: "Carousel: Renewal checklist", agent: "linkedin", when: "Thu 15:20", cost: "$0.12", tool: "GPT Image", why: "You asked" },
  { id: "u7", what: "AI answers check", agent: "search", when: "Fri 6:00", cost: "$0.24", tool: "OpenAI, Gemini", why: "Schedule" },
];

export const SCHEDULES: Schedule[] = [
  { id: "c1", what: "Rank check", agent: "search", when: "Mondays 6:00", price: "$0.08 a run · $0.35 a month", state: "on" },
  { id: "c2", what: "Weekly review", agent: "chief", when: "Mondays 8:00", state: "on" },
  { id: "c3", what: "AI answers check", agent: "search", when: "Fridays 6:00", price: "$0.24 a run · $1.04 a month", state: "money", note: "Paused: wallet empty" },
  { id: "c4", what: "Read competitors", agent: "search", when: "1st of the month", price: "$1.96 a run", state: "failed", note: "Last run failed: DataForSEO didn't answer" },
  { id: "c5", what: "Clicks by page", agent: "search", when: "Daily 5:00", state: "connect", note: "Waiting for Search Console" },
  { id: "c6", what: "Account scoring", agent: "abm", when: "Daily 8:00", price: "$0.42 a run", state: "locked", note: "Set by your GTM Engineers team" },
  { id: "c7", what: "Trending topics", agent: "linkedin", when: "Wednesdays", price: "$0.03 a run", state: "off" },
];

export const CONNECTIONS: Conn[] = [
  { id: "hubspot", tool: "HubSpot", domain: "hubspot.com", state: "failing", who: "sarah@fernway.io", used: "Results, ABM, Outbound", sync: "Sync failing since Dec 3" },
  { id: "gsc", tool: "Search Console", domain: "search.google.com", state: "on", who: "sarah@fernway.io", used: "Search, Results", sync: "Synced 2h ago" },
  { id: "linkedin", tool: "LinkedIn", domain: "linkedin.com", state: "signedout", who: "Sarah Kim", used: "LinkedIn", sync: "Signed out Dec 4 · 2 posts held" },
  { id: "gads", tool: "Google Ads", domain: "ads.google.com", state: "on", who: "ads@fernway.io", used: "Ads, Results", sync: "Synced 1h ago" },
  { id: "lads", tool: "LinkedIn Ads", domain: "linkedin.com", state: "on", who: "Sarah Kim", used: "ABM, Results", sync: "Synced 3h ago" },
  { id: "claude", tool: "Claude", domain: "claude.ai", state: "on", who: "sarah@fernway.io", used: "Writing (every agent)", sync: "Connected Nov 12" },
  { id: "github", tool: "GitHub", domain: "github.com", state: "on", who: "fernway/site", used: "Search publishing", sync: "Connected Nov 20" },
  { id: "mailchimp", tool: "Mailchimp", domain: "mailchimp.com", state: "off", used: "Newsletter", how: "key" },
  { id: "slack", tool: "Slack", domain: "slack.com", state: "off", used: "Notifications" },
  { id: "beehiiv", tool: "beehiiv", domain: "beehiiv.com", state: "soon", used: "Newsletter" },
];

export const MEMBERS: Member[] = [
  { id: "m1", name: "Sarah Kim", email: "sarah@fernway.io", role: "Owner", access: "Marketing · everything" },
  { id: "m2", name: "Jordan Lee", email: "jordan@fernway.io", role: "Admin", access: "Sales lead · approves Outbound and ABM hand-offs" },
  { id: "m3", name: "Marcus Reed", email: "marcus@fernway.io", role: "Member", access: "Sales rep (account executive) · posts on LinkedIn · edits LinkedIn and Outbound" },
  { id: "m4", name: "Priya Nair", email: "priya@fernway.io", role: "Viewer", access: "Sales rep · view only, Results first" },
  // Invited, not joined yet (the join link waits 7 days).
  { id: "m5", name: "Alex Rivera", email: "alex@fernway.io", role: "Member", access: "Content · edits Search and LinkedIn", state: "invited" },
];

export const BUDGETS: Budget[] = [
  { id: "g1", name: "Search", used: 400, cap: 500, people: "Sarah", resets: "resets in 9 days", state: "alert" },
  { id: "g2", name: "Outbound", used: 300, cap: 300, people: "Jordan, Marcus, Priya", resets: "resets Jan 1", state: "used" },
  { id: "g3", name: "ABM ads", used: 1400, cap: 2000, people: "Sarah, Jordan", resets: "resets Jan 1" },
  { id: "g4", name: "Everything else", used: 212, cap: 1000, people: "Everyone", resets: "resets Jan 1" },
];

export const FACTS: Fact[] = [
  { id: "f1", section: "What we sell", text: "Fernway Core: contract repository, approvals and renewal reminders", source: "fernway.io/product", readBy: ["search", "outbound", "abm"], pinned: true },
  { id: "f2", section: "What we sell", text: "From $49 a month per team", source: "fernway.io/pricing · read Dec 4", readBy: ["search", "outbound"], look: "clash" },
  { id: "f3", section: "Who we sell to", text: "Legal and ops leads at US companies with 50–500 people", source: "You wrote it", readBy: ["abm", "outbound", "linkedin"] },
  { id: "f4", section: "Proof", text: "Brightwell Legal cut renewal misses to zero in 3 months", source: "fernway.io/customers/brightwell", readBy: ["search", "linkedin", "creatives"], look: "new" },
  { id: "f5", section: "Competitors", text: "Ironclad, Juro, ContractWorks, PandaDoc", source: "Site read · Dec 4", readBy: ["search", "abm"] },
  { id: "f6", section: "Voice", text: "Plain, calm, practical. No hype words.", source: "You wrote it", readBy: ["search", "linkedin", "newsletter"] },
  { id: "f7", section: "Rules", text: "Never name a competitor in published copy without a yes", source: "You wrote it", readBy: ["search", "linkedin", "creatives", "ads"] },
  { id: "f8", section: "What works", text: "Checklist posts get 3× the usual saves on LinkedIn", source: "Learned by LinkedIn · Nov", readBy: ["linkedin"], look: "new" },
  { id: "f9", section: "History", text: "Rebranded from ClauseKit in 2024", source: "fernway.io/about", readBy: ["search"], look: "replaced" },
];

export const ICPS: Icp[] = [
  { id: "i1", name: "Legal ops at mid-size companies", titles: "Head of Legal Ops, General Counsel", size: "50–500 people", where: "United States", industry: "Software, fintech", usedBy: "ABM, Outbound" },
  { id: "i2", name: "Ops leads at agencies", titles: "COO, Head of Operations", size: "20–200 people", where: "United States", industry: "Agencies, services", usedBy: "Outbound" },
];

/** Headline numbers (dashboards.md §4) and per-agent cards (§5). One source per number, named on hover. */
export const HEADLINE = [
  { key: "pipeline", label: "Pipeline created", value: "$1.24M", delta: "+18%", good: true, spark: [3, 4, 5, 6, 7, 8, 9], source: "From HubSpot · Oct 1–Dec 5" },
  { key: "meetings", label: "Meetings booked", value: "46", delta: "+9", good: true, spark: [2, 3, 3, 5, 6, 6, 7], source: "From HubSpot meetings · Oct 1–Dec 5" },
  { key: "won", label: "Won", value: "$310K", delta: "+$42K", good: true, spark: [1, 1, 3, 3, 5, 6, 7], source: "From HubSpot · win rate 24%" },
  { key: "cpo", label: "Cost per opportunity", value: "$412", delta: "$38 better", good: true, spark: [8, 7, 6, 6, 5, 4, 4], source: walletOn() ? "Wallet + ad spend ÷ 31 opportunities" : "Runs + ad spend ÷ 31 opportunities" },
];
export const HEADLINE_NO_CRM = [
  { key: "clicks", label: "Clicks", value: "12.4K", delta: "+22%", good: true, spark: [3, 4, 4, 5, 6, 7, 8], source: "From Search Console" },
  { key: "aishare", label: "AI answers share", value: "24%", delta: "+6 pts", good: true, spark: [2, 3, 3, 4, 4, 5, 6], source: "ChatGPT, Gemini, AI Overviews · 3 runs each" },
  { key: "replies", label: "Replies", value: "84", delta: "+12", good: true, spark: [2, 2, 3, 4, 5, 5, 6], source: "From Outbound" },
  { key: "spend", label: "Spend", value: "$8,420", delta: "84% of budget", good: true, spark: [2, 3, 4, 5, 6, 7, 8], source: walletOn() ? "Wallet + ad platforms" : "Runs + ad platforms" },
];
export const BY_WEEK = [
  { week: "Oct 6", search: 40, abm: 60, outbound: 30, linkedin: 10, ads: 20, other: 10 },
  { week: "Oct 13", search: 55, abm: 70, outbound: 35, linkedin: 12, ads: 25, other: 8 },
  { week: "Oct 20", search: 50, abm: 90, outbound: 40, linkedin: 15, ads: 30, other: 12 },
  { week: "Oct 27", search: 65, abm: 85, outbound: 45, linkedin: 14, ads: 28, other: 10 },
  { week: "Nov 3", search: 70, abm: 110, outbound: 50, linkedin: 18, ads: 35, other: 9 },
  { week: "Nov 10", search: 72, abm: 120, outbound: 48, linkedin: 20, ads: 32, other: 14 },
  { week: "Nov 17", search: 80, abm: 130, outbound: 55, linkedin: 22, ads: 38, other: 11 },
  { week: "Nov 24", search: 78, abm: 125, outbound: 60, linkedin: 21, ads: 40, other: 13 },
  { week: "Dec 1", search: 90, abm: 150, outbound: 62, linkedin: 25, ads: 42, other: 12 },
];
export const SPEND = { used: 8420, cap: 10000, rows: [
  { label: "Ads", used: 5900, cap: 6000 }, { label: "ABM ads", used: 1400, cap: 2000 }, { label: "Data", used: 1120, cap: 1500 }, { label: "Tools", used: 0, cap: 0, note: "$0 · your own AI" },
] };
export const AGENT_CARDS: AgentCard[] = [
  { agent: "search", nums: [{ label: "Clicks", value: "12.4K", delta: "+22%", good: true }, { label: "Top-10 keywords", value: "38", delta: "6 up", good: true }, { label: "AI answers share", value: "24%", delta: "+6 pts", good: true }], moved: "Clause library page now #3 (5 up)", source: "Search Console · rank check · AI answers check" },
  { agent: "abm", nums: [{ label: "Engaged accounts", value: "31 of 60" }, { label: "Opportunities", value: "9", delta: "+3", good: true }, { label: "Moved stage", value: "14" }], moved: "Brightwell Legal → Opportunity, $80K", source: "ABM score (email opens counted, machine opens left out) · HubSpot" },
  { agent: "outbound", nums: [{ label: "Positive replies", value: "84 · 6.1%" }, { label: "Meetings", value: "22", delta: "+5", good: true }, { label: "Sent", value: "1,380" }], moved: "Legal-ops play booked 9 of 22", source: "Outbound · HubSpot" },
  { agent: "linkedin", nums: [{ label: "Posts published", value: "36" }, { label: "Impressions", value: "—", missing: "Not tracked yet" }, { label: "Followers gained", value: "—", missing: "Not tracked yet" }], moved: "Tuesday's carousel got 3× the usual saves", source: "LinkedIn (impressions need LinkedIn's analytics access)" },
  { agent: "newsletter", nums: [{ label: "Issues sent", value: "7" }, { label: "Subscribers", value: "4,212" }, { label: "Click rate", value: "4.1%" }], moved: "Issue #7 of The Clause: 172 people clicked", source: "Mailchimp (clicks only; opens not counted)" },
  { agent: "ads", nums: [{ label: "Spend vs cap", value: "$5,900 of $6,000" }, { label: "Leads", value: "143", delta: "+21", good: true }, { label: "Cost per lead", value: "$41", delta: "$38 better", good: true }], moved: "Paused 2 weak ads, cost per lead down", source: "Google Ads · LinkedIn Ads" },
  { agent: "creatives", nums: [{ label: "Approved", value: "40" }, { label: "Live in ads", value: "18" }, { label: "Best CTR", value: "1.9%" }], moved: "New proof ad: 1.9% CTR", source: "Creatives · ad platforms" },
];
export const WINS = [
  { name: "Brightwell Legal", amount: "$80K", from: "ABM + Search", when: "Nov 28" },
  { name: "Northwind Ops", amount: "$46K", from: "Outbound", when: "Nov 19" },
  { name: "Harbor & Pine", amount: "$38K", from: "Search", when: "Nov 12" },
  { name: "Quill Partners", amount: "$31K", from: "LinkedIn + Ads", when: "Nov 4" },
  { name: "Mesa Health", amount: "$28K", from: "ABM", when: "Oct 30" },
];
export const SHIPPED = "14 pages published · 36 posts · 7 issues · 1,380 emails · 40 creatives approved";

export const STYLES = [
  { id: "st1", name: "Fernway calm", main: true, kind: "Carousel" },
  { id: "st2", name: "Proof numbers", kind: "Infographic" },
  { id: "st3", name: "Checklist", kind: "Carousel" },
];
export const BRAND = {
  colours: ["#155dfc", "#0f172a", "#f8fafc", "#14b8a6"],
  heading: "Inter Tight", body: "Inter", voice: "Plain, calm, practical", look: "Clean, lots of white, one blue",
  products: ["Fernway Core", "Renewal reminders", "Approvals"],
};

/** The sidebar's Work link with the one needs-you count for the whole workspace: "Work · 23". */
export function workLabel(): string {
  const n = allWork().filter((w) => w.group === "needs").length;
  return n ? `Work · ${n}` : "Work";
}
