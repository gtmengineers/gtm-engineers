// Goal playbooks. A playbook can chase a goal with a budget and a date instead of moving people through
// steps: "50k followers on X, LinkedIn and Instagram by June 30", "$1,000 on Google and Meta ads", "find influencers
// who boosted launches like ours and get their prices". Same shape for all three:
//   goal + budget + date → research (reads shown with their cost first) → a plan a person approves (review 1)
//   → it runs (every draft still approved, review 2) → a daily review against the goal: moves as Work cards, with why.
// Shared by the server (pipeline/b/goal-jobs.ts) and the demo, so both show the same plan and the same reasons.
// Research and numbers come from recorded answers while data reads are off on a server, and say so ("Test numbers").

import { msg } from "@/lib/i18n";
import { AGENT_NAMES, type PlayAgent } from "./any-goal";
export type GoalKind = "followers" | "ads" | "influencers" | "revenue" | "meetings" | "custom";
export type Goal = {
  kind: GoalKind;
  /** 50000 followers · 40 conversions · 1000 people with a price. */ target: number;
  unit: string;
  budget?: number;
  /** ISO date (yyyy-mm-dd). */ by?: string;
  channels: string[];
  plan?: GoalPlan;
  /** Daily readings, oldest first. */ progress?: { day: string; value: number }[];
  review?: GoalReview;
  /** Where the numbers come from: the customer's connected accounts, numbers they log, or recorded test numbers. */ source?: "connected" | "logged" | "test";
  /** Where it starts today (revenue, followers). */ start?: number;
  /** Revenue goals: the usual deal size. */ dealSize?: number;
  /** Is it possible, from the usual B2B numbers (null until the questions are answered). */ check?: GoalCheck;
  /** Any other goal (kind "custom"): the goal in the customer's words; its steps are plays (lib/any-goal.ts). */ what?: string;
  /** Followers goals: the accounts counted each day ("none": numbers are logged by hand). */ handles?: Handles | "none";
};
export type GoalCheck = { verdict: "possible" | "stretch" | "no"; line: string; math: string[]; options: { label: string; say: string }[]; assumptions: string };
export type GoalQuestion = { key: "budget" | "by" | "start" | "dealSize" | "target" | "handles"; ask: string; field: string; picks: { label: string; value: string }[]; placeholder: string };
export type GoalPlan = {
  state: "researching" | "ready" | "approved";
  at: string;
  approvedAt?: string;
  research: { title: string; line: string }[];
  items: { key: string; label: string; line: string; agent: GoalAgent }[];
  /** Ads only: the daily split per campaign, in dollars. */ split?: { campaign: string; daily: number }[];
  cost: string;
  /** Recorded research (data reads are off on this server): shown as "Test research". */ test?: boolean;
};
export type GoalAgent = "chief" | "linkedin" | "creatives" | "ads" | "search" | "pr" | "outbound" | "abm" | "newsletter";
export type GoalMove = { key: string; title: string; why: string; kind: "behind" | "ahead" | "budget" | "pick" | "learning" | "note"; action?: { job: string; input: Record<string, unknown>; label: string } };
export type GoalReview = { day: string; line: string; moves: GoalMove[] };

const num = (s: string) => { const m = s.replace(/,/g, "").match(/([\d.]+)\s*(k|m)?\b/i); if (!m) return 0; const n = parseFloat(m[1]!); return Math.round(m[2]?.toLowerCase() === "k" ? n * 1000 : m[2]?.toLowerCase() === "m" ? n * 1e6 : n); };
const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const iso = (d: Date) => d.toISOString().slice(0, 10);
export const fmt = (n: number) => n.toLocaleString("en-US");
export const money = (n: number) => `$${n.toLocaleString("en-US", { maximumFractionDigits: 0 })}`;
export function shortDate(isoDay: string) { const [y, m, d] = isoDay.split("-").map(Number); return `${MONTHS[(m ?? 1) - 1]![0]!.toUpperCase()}${MONTHS[(m ?? 1) - 1]!.slice(1)} ${d}${y !== new Date().getUTCFullYear() ? `, ${y}` : ""}`; }

/** "by June 30" · "by 30 Jun 2027" · "in 90 days" · "in 3 months" → a date; none → undefined. */
function dateIn(text: string, now: Date): string | undefined {
  const t = text.toLowerCase();
  const m = t.match(/\bby\s+(?:the\s+)?(?:(\d{1,2})\s+)?([a-z]{3,9})\.?(?:\s+(\d{1,2}))?(?:,?\s+(\d{4}))?/);
  if (m) {
    const mi = MONTHS.indexOf(m[2]!.slice(0, 3));
    if (mi >= 0) {
      const day = Number(m[1] ?? m[3] ?? 28);
      let y = Number(m[4] ?? now.getUTCFullYear());
      const d = new Date(Date.UTC(y, mi, day));
      if (!m[4] && d < now) { y += 1; d.setUTCFullYear(y); }
      return iso(d);
    }
  }
  const r = t.match(/\b(?:in|over|for)\s+(?:the\s+next\s+)?(\d+|a|one|two|three|six)\s+(day|week|month)s?\b/);
  if (r) {
    const n = ({ a: 1, one: 1, two: 2, three: 3, six: 6 } as Record<string, number>)[r[1]!] ?? Number(r[1]);
    const d = new Date(now);
    if (r[2] === "month") d.setUTCMonth(d.getUTCMonth() + n); else d.setUTCDate(d.getUTCDate() + n * (r[2] === "day" ? 1 : 7));
    return iso(d);
  }
  const qy = t.match(/\b(this|next)\s+(quarter|year)\b|\bby\s+(?:the\s+)?end\s+of\s+(?:the\s+)?(quarter|year)\b/);
  if (qy) {
    const unit = qy[2] ?? qy[3], next = qy[1] === "next";
    if (unit === "year") return `${now.getUTCFullYear() + (next ? 1 : 0)}-12-31`;
    const qEnd = Math.floor(now.getUTCMonth() / 3) * 3 + 3 + (next ? 3 : 0);
    return iso(new Date(Date.UTC(now.getUTCFullYear(), qEnd, 0)));
  }
  return undefined;
}

/** The goal in the customer's words, if there is one. People playbooks ("watch this page…") have none. */
export function readGoal(text: string, now = new Date()): Goal | null {
  const g = readGoalWords(text, now);
  if (!g) return null;
  const c = checkGoal(g, now);
  return c ? { ...g, check: c } : g;
}

/** "$10M", "10 million", "2.5m", "$40k" → a number. */
/** "a million", "half a million", "two hundred thousand" → digits the reader takes. */
const spelled = (s: string) => s.toLowerCase().replace(/\bhalf an? /g, "0.5 ").replace(/\b(an?|one)\s+(hundred|thousand|million|billion)\b/g, "1 $2")
  .replace(/\b(two|three|four|five|six|seven|eight|nine|ten)\b/g, (w) => String(["two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"].indexOf(w) + 2))
  .replace(/(\d+(?:\.\d+)?)\s+hundred\s+thousand\b/g, (_, n) => `${Number(n) * 100} thousand`);
export function amount(s: string): number {
  const m = spelled(s).replace(/,/g, "").match(/([\d.]+)\s*(k|thousand|mm|m|million|bn|b|billion)?\b/i);
  if (!m) return 0;
  const u = (m[2] ?? "").toLowerCase();
  return Math.round(parseFloat(m[1]!) * (u === "k" || u === "thousand" ? 1e3 : u === "m" || u === "mm" || u === "million" ? 1e6 : u === "b" || u === "bn" || u === "billion" ? 1e9 : 1));
}
const FIELDS = { budget: "Budget", by: "Target date", start: "Starting point", dealSize: "Deal size", target: "Target", handles: "Accounts" } as const;
/** Answers to the builder's questions come as labelled lines ("Budget: $50,000"); the last one said wins. */
function fields(text: string): { rest: string; f: Partial<Record<keyof typeof FIELDS, string>> } {
  const f: Partial<Record<keyof typeof FIELDS, string>> = {};
  const rest = text.split("\n").filter((line, i) => {
    // A later line that changes a number in words: "change the target to 10 podcasts", "make it 10", "move the date
    // to August", "set the budget to $500". Never the goal's own first line ("Make 50 sales by June" is a goal).
    const said = i > 0 && !/:/.test(line) ? line.match(/^\s*(?:please\s+)?(?:change|set|make|move|update)\s+(?:(?:the\s+)?(target|goal|number|date|deadline|budget)\s+(?:to\s+|is\s+)?|it\s+(?:to\s+)?(?=\$?\d|by\s))(.+?)\s*\.?\s*$/i) : null;
    if (said) {
      const v = said[2]!; const k = (said[1] ?? "").toLowerCase();
      if (k === "budget" || /^\$/.test(v)) { f.budget = v; return false; }
      if (k === "date" || k === "deadline" || /^by\s/i.test(v)) { f.by = v.replace(/^by\s+/i, ""); return false; }
      if (/\d/.test(v)) { f.target = v; return false; }
    }
    const m = line.match(/^\s*(budget|target date|starting point|deal size|target|accounts)\s*:\s*(.+?)\s*\.?\s*$/i);
    if (!m) return true;
    const k = (Object.keys(FIELDS) as (keyof typeof FIELDS)[]).find((x) => FIELDS[x].toLowerCase() === m[1]!.toLowerCase())!;
    f[k] = m[2]!;
    return false;
  }).join("\n");
  return { rest, f };
}

/** A "Target date:" answer → a date ("in 12 months", "June 30", "next year", "2027-06-30"), or nothing if unreadable. */
const fieldDate = (v: string, now: Date) => (/^\d{4}-\d\d-\d\d$/.test(v.trim()) ? v.trim() : dateIn(/^(by|in|over|for|this|next|end)\b/i.test(v.trim()) ? v : `by ${v}`, now) ?? dateIn(v, now));
function readGoalWords(text: string, now: Date): Goal | null {
  const { rest, f } = fields(text);
  const g = readGoalFree(rest, now);
  if (!g) return null;
  // An answer with no number in it leaves the question open (it's asked again), except "none" for a budget.
  const ok = (v?: string) => v !== undefined && /\d/.test(spelled(v));
  if (f.budget !== undefined) { if (/^(none|no)\b/i.test(f.budget)) g.budget = 0; else if (ok(f.budget)) g.budget = amount(f.budget); }
  const d = f.by ? fieldDate(f.by, now) : undefined;
  if (d) g.by = d;
  if (ok(f.start) || /^(none|no|zero)\b/i.test(f.start ?? "x")) g.start = amount(f.start ?? "0");
  if (ok(f.dealSize) && amount(f.dealSize!)) g.dealSize = amount(f.dealSize!);
  if (g.kind === "followers") { const h = readHandles(`${rest}\n${f.handles ?? ""}`); if (Object.keys(h).length) g.handles = h; else if (f.handles && /^(none|skip|no)\b/i.test(f.handles)) g.handles = "none"; }
  if (f.target) { const n = amount(f.target); if (n && g.kind === "custom" && g.what && n !== g.target) g.what = g.what.replace(new RegExp(`(?<![\\d.,])${g.target}(?![\\d.,])`), fmt(n)); if (n) g.target = n; if (g.kind === "revenue" && /pipeline/i.test(f.target)) g.unit = "pipeline"; }
  return g;
}

function readGoalFree(text: string, now: Date): Goal | null {
  const t = text.toLowerCase();
  // A change in words is added under the old words: the last amount said wins ("make it 80k").
  const last = (re: RegExp) => [...t.matchAll(re)].at(-1);
  const b = last(/\$\s?([\d,.]+\s*k?)/g);
  const budget = b ? num(b[1]!) : undefined;
  const by = dateIn(text, now);
  const nets = [/\b(x|twitter)\b/.test(t) && "X", /\blinkedin\b/.test(t) && "LinkedIn", /\binstagram\b/.test(t) && "Instagram"].filter(Boolean) as string[];
  if (/\b(influencers?|creators?|kols?)\b/.test(t) && /\b(price|pricing|rates?|cost|quote|repost|retweet|launch)/.test(t)) {
    const people = last(/([\d,.]+\s*k?)\s*(people|influencers|creators|names)/g);
    return { kind: "influencers", target: people ? num(people[1]!) : 1000, unit: "people asked for a price", ...(budget ? { budget } : {}), ...(by ? { by } : {}), channels: nets.length ? nets : ["X"] };
  }
  const f = last(/([\d,.]+\s*[km]?)\s*(?:new\s+)?followers?/g);
  if (f) return { kind: "followers", target: num(f[1]!), unit: "followers", ...(budget ? { budget } : {}), ...(by ? { by } : {}), channels: nets.length ? nets : ["X", "LinkedIn", "Instagram"] };
  // Revenue and pipeline: the amount said with the revenue word is the target; an amount said with spend words is the budget.
  const AMT = String.raw`\$?\s?([\d][\d,.]*\s*(?:k|thousand|mm|m|million|bn|b|billion)?)`;
  const rev = last(new RegExp(`${AMT}\\s*(?:in\\s+|of\\s+|new\\s+|more\\s+|annual\\s+|a year in\\s+)*(revenue|arr|mrr|bookings|sales|pipeline)\\b`, "g"))
    ?? last(new RegExp(`\\b(revenue|arr|bookings|pipeline)\\s+(?:of|to|at)\\s+${AMT}`, "g"));
  if (rev) {
    const word = (rev[2] && /[a-z]/.test(rev[2]) ? rev[2] : rev[1])!;
    const amt = amount((/[a-z]/.test(rev[1]!) && !/\d/.test(rev[1]!) ? rev[2] : rev[1])!);
    if (amt >= 1000) {
      const sp = last(new RegExp(`(?:spend|budget(?:\\s+of)?|invest|willing to put)\\s+(?:up to\\s+|about\\s+)?${AMT}`, "g")) ?? last(new RegExp(`${AMT}\\s+(?:budget|to spend|for marketing|for ads|marketing budget)`, "g"));
      const d = /\bpipeline\b/.test(word) ? "pipeline" : "revenue";
      return { kind: "revenue", target: amt, unit: d, ...(sp ? { budget: amount(sp[1]!) } : {}), ...(by ? { by } : {}), channels: [] };
    }
  }
  const mt = last(/([\d,]+)\s+(?:new\s+|qualified\s+|sales\s+)?(?:meetings|demos booked|sales calls)\b/g);
  if (mt) {
    const sp = last(/(?:spend|budget(?:\s+of)?|invest)\s+(?:up to\s+)?\$\s?([\d,.]+\s*k?)/g) ?? last(/\$\s?([\d,.]+\s*k?)\s+(?:budget|to spend)/g);
    return { kind: "meetings", target: num(mt[1]!), unit: "meetings", ...(sp ? { budget: num(sp[1]!) } : budget ? { budget } : {}), ...(by ? { by } : {}), channels: [] };
  }
  if (budget && /\b(ads?|google|meta|facebook|campaigns?|keywords?|remarketing|retargeting|ppc)\b/.test(t)) {
    const conv = t.match(/([\d,]+)\s*(conversions?|leads?|sign-?ups?|demos?|trials?|downloads?)/);
    const ch = [/\bgoogle\b|\bkeywords?\b|\bsearch\b/.test(t) && "Google", /\b(meta|facebook|instagram)\b/.test(t) && "Meta", /\blinkedin\b/.test(t) && "LinkedIn"].filter(Boolean) as string[];
    const d = by ?? (() => { const x = new Date(now); x.setUTCDate(x.getUTCDate() + 30); return iso(x); })();
    return { kind: "ads", target: conv ? num(conv[1]!) : Math.max(10, Math.round(budget / 50)), unit: conv ? conv[2]!.replace(/s$/, "") + "s" : "conversions", budget, by: d, channels: ch.length ? ch : ["Google", "Meta"] };
  }
  return anyGoal(text, by, budget);
}

/** Any other goal: goal words, then what it counts ("20 podcast appearances") or a plain outcome
 *  ("launch in Germany"). Step lists ("1. … 2. …") and people playbooks (a page, visitors, job changes) are not goals. */
const GOAL_WORDS = /^\s*(?:(?:our|my|the) goal(?: is)?(?: to)?:?|goal:|(?:we|i) (?:want|need|would like|'d like) to|help (?:us|me) to?|let's)?\s*(get|reach|hit|grow|launch|land|win|book|sign|be|become|appear|rank|double|triple|increase|reduce|cut|run|host|publish|expand|enter|break into|go|build|generate|drive|create|start|close|earn|achieve|secure|collect|gather|have|make)\b/i;
const NOT_GOAL = /linkedin\.com\/|\b(visit(ing|ors)? (our|my) (site|website)|changed jobs?|job changes?|engagers|likers|commenters)\b/i;
const UNIT_STOP = /^(by|in|on|at|for|before|within|per|a|an|the|this|next|from|to|and|or|with|each|every|of)$/i;
function anyGoal(text: string, by: string | undefined, budget: number | undefined): Goal | null {
  const first = text.split(/\n/)[0]!.trim();
  if (!GOAL_WORDS.test(first) || NOT_GOAL.test(text) || text.split(/\n/).filter((l) => /^\s*\d+[.)]\s/.test(l)).length >= 3) return null;
  const what = first.replace(/\s+/g, " ").replace(/[.!]+$/, "").slice(0, 140);
  // The first count that isn't money or a year: "20 podcast appearances", "3 new partners", "500 sign-ups".
  let target = 1, unit = "done";
  for (const m of first.matchAll(/(?<![$\d.,])(\d[\d,]*(?:\.\d+)?)\s*(k|m)?\b\s+((?:[a-z][a-z0-9'-]*\s*){1,4})/gi)) {
    const n = num(`${m[1]}${m[2] ?? ""}`);
    if (!n || (n >= 1900 && n <= 2100 && !m[2])) continue;
    const ws = m[3]!.trim().split(/\s+/); const kept: string[] = [];
    for (const w of ws) { if (UNIT_STOP.test(w) || MONTHS.includes(w.slice(0, 3).toLowerCase()) && kept.length) break; kept.push(w); }
    if (!kept.length || /^(days?|weeks?|months?|years?|quarters?|percent|%)$/i.test(kept[0]!)) continue;
    target = n; unit = kept.join(" ").replace(/^new /, "new "); break;
  }
  return { kind: "custom", what, target, unit, ...(budget ? { budget } : {}), ...(by ? { by } : {}), channels: [] };
}

export function goalName(g: Goal): string {
  if (g.kind === "followers") return `Grow to ${g.target >= 1000 ? `${+(g.target / 1000).toFixed(1)}k` : g.target} followers${g.by ? ` by ${shortDate(g.by)}` : ""}`;
  if (g.kind === "ads") return `Get more from ${money(g.budget ?? 0)} in ${g.channels.join(" + ")} ads`;
  if (g.kind === "revenue") return `Reach ${short$(g.target)} in ${g.unit}${g.by ? ` by ${shortDate(g.by)}` : ""}`;
  if (g.kind === "meetings") return `Book ${fmt(g.target)} meetings${g.by ? ` by ${shortDate(g.by)}` : ""}`;
  if (g.kind === "custom") { const w = (g.what ?? "Your goal").replace(/^(?:(?:our|my|the) goal(?: is)?(?: to)?:?|goal:|(?:we|i) (?:want|need|would like|'d like) to|help (?:us|me) to?|let's)\s*/i, ""); const n = w.charAt(0).toUpperCase() + w.slice(1); return n.length > 60 ? `${n.slice(0, 58).replace(/\s+\S*$/, "")}…` : n; }
  return `Find influencers for a launch`;
}
/** A goal's number as people say it: money for revenue, a count otherwise. */
export const goalNum = (g: Pick<Goal, "kind">, n: number) => (g.kind === "revenue" ? money(n) : fmt(n));
export const short$ = (n: number) => (n >= 1e9 ? `$${+(n / 1e9).toFixed(1)}B` : n >= 1e6 ? `$${+(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `$${+(n / 1e3).toFixed(n < 1e4 ? 1 : 0)}k` : money(n));
export function goalLine(g: Goal): string {
  const parts = [g.kind === "custom" && g.unit === "done" ? null : g.kind === "revenue" ? `${short$(g.target)} ${g.unit}` : `${fmt(g.target)} ${g.unit}`, g.start ? `from ${g.kind === "revenue" ? short$(g.start) : fmt(g.start)}` : null, g.by && `by ${shortDate(g.by)}`, g.budget && (g.kind === "ads" ? `${money(g.budget)} to spend` : `${money(g.budget)} budget`), g.channels.join(" · ")].filter(Boolean);
  return parts.join(" · ");
}

/** The steps a goal of each kind runs (the playbook's step list). */
export type GoalStepId =
  | "g.research.content" | "g.plan.content" | "g.make.posts" | "g.todo.comments" | "g.ads.grow" | "g.review.followers"
  | "g.research.keywords" | "g.make.meta" | "g.make.remarketing" | "g.ads.split" | "g.check.tags" | "g.review.ads"
  | "g.src.launches" | "g.src.boosters" | "g.find.profiles" | "g.todo.rateAsk" | "g.sheet.prices" | "g.pick.budget"
  | "g.rev.math" | "g.rev.accounts" | "g.rev.outbound" | "g.rev.abm" | "g.rev.content" | "g.review.revenue" | "g.review.custom";
export type GoalStep = { id: GoalStepId; agent: GoalAgent; label: string; often: string; cost?: string; can: "yes" | "partly"; note?: string };
export const GOAL_STEPS: Record<GoalKind, GoalStep[]> = {
  revenue: [], meetings: [],
  // Any other goal: its steps are plays picked for it (lib/any-goal.ts); this check runs after them.
  custom: [{ id: "g.review.custom", agent: "chief", label: "Daily check against the goal", often: "Daily 9:00 AM", can: "yes", note: "You log the number, or it's read from a connected account; what to change goes on Work" }],
  followers: [
    { id: "g.research.content", agent: "linkedin", label: "Research what works for accounts like yours", often: "Weekly", cost: "about $4 a week", can: "yes", note: "Top posts in your topics on each network, who your buyers follow, which formats win" },
    { id: "g.plan.content", agent: "chief", label: "The plan: topics, formats, posting days, weekly targets", often: "Once, then weekly", can: "yes", note: "You approve it before anything is made" },
    { id: "g.make.posts", agent: "creatives", label: "Make the posts and videos", often: "Each week", can: "yes", note: "Each draft waits for your yes" },
    { id: "g.todo.comments", agent: "linkedin", label: "Comment on 10 posts a day: a to-do with drafts", often: "Daily", can: "yes", note: "X and LinkedIn let no tool comment for you: you post them" },
    { id: "g.ads.grow", agent: "ads", label: "Follower ads with your budget", often: "From week 2", can: "partly", note: "Drafts only until your ad accounts are connected" },
    { id: "g.review.followers", agent: "chief", label: "Daily review against the goal", often: "Daily 9:00 AM", can: "yes", note: "Your follower count each day (you log it, or it's read from the accounts you named) against the goal: behind or ahead, and what to change, on Work" },
  ],
  ads: [
    { id: "g.research.keywords", agent: "search", label: "Find the Google keywords to bid on", often: "Once, then weekly", cost: "about $2", can: "yes", note: "From your keyword plan and competitors' ads" },
    { id: "g.make.meta", agent: "creatives", label: "Make the Meta ads", often: "Once, then as they tire", can: "yes", note: "3 to start; each waits for your yes" },
    { id: "g.make.remarketing", agent: "creatives", label: "Make the remarketing video for site visitors", often: "Once", can: "yes", note: "People who visited in the last 30 days" },
    { id: "g.ads.split", agent: "ads", label: "Split the budget and set it up", often: "Once", can: "partly", note: "Drafts only until Google Ads and Meta are connected" },
    { id: "g.check.tags", agent: "ads", label: "Check the conversion tags fire", often: "Daily", can: "partly", note: "Needs the tags on your site; read from the warehouse" },
    { id: "g.review.ads", agent: "ads", label: "Daily review: budget up or down, with why", often: "Daily 9:00 AM", can: "yes", note: "Real spend and conversions from your ad accounts; no moves in the first 5 days or under 10 conversions" },
  ],
  influencers: [
    { id: "g.src.launches", agent: "pr", label: "Launches like yours", often: "Once", can: "yes", note: "We pick them from the launch-video directory, or you pick the ones you like" },
    { id: "g.src.boosters", agent: "pr", label: "Who quoted and reposted each launch", often: "Once", cost: "about $2 a launch", can: "yes", note: "Quote posts need your X account connected" },
    { id: "g.find.profiles", agent: "pr", label: "Each person's followers, bio and site", often: "Once", cost: "$0.0002 a person", can: "yes" },
    { id: "g.todo.rateAsk", agent: "pr", label: "Ask each for their price: a to-do with the message", often: "Daily, in batches", can: "yes", note: "X lets no tool send mass DMs: you send each one" },
    { id: "g.sheet.prices", agent: "pr", label: "Their prices in one sheet", often: "As they reply", can: "yes", note: "Each ask has a 30-second price form; a price sent in a reply, you type in" },
    { id: "g.pick.budget", agent: "chief", label: "Pick who to pay within your budget", often: "When prices are in", can: "yes", note: "Cost per 1,000 followers, audience fit, launches they boosted" },
  ],
};
const REV_STEPS: GoalStep[] = [
  { id: "g.rev.math", agent: "chief", label: "Work back from the goal: deals, meetings and accounts needed", often: "Once, then monthly", can: "yes", note: "From your deal size and the usual B2B rates; your CRM's own rates once connected" },
  { id: "g.rev.accounts", agent: "outbound", label: "Find the accounts and people that fit your ICPs", often: "Weekly", cost: "$0.40 a person found", can: "yes", note: "Accounts showing buying signals first" },
  { id: "g.rev.outbound", agent: "outbound", label: "Outbound to them: emails and LinkedIn to-dos", often: "Daily", can: "yes", note: "Each email waits for your yes until you turn on sending" },
  { id: "g.rev.abm", agent: "abm", label: "ABM on the top accounts: ads and 1:1 pages", often: "Weekly", can: "partly", note: "LinkedIn ads stay drafts until your ad account is connected" },
  { id: "g.rev.content", agent: "search", label: "Pages that rank for what your buyers search", often: "Weekly", can: "yes", note: "Each draft waits for your yes" },
  { id: "g.review.revenue", agent: "chief", label: "Daily review: meetings and pipeline against the goal", often: "Daily 9:00 AM", can: "yes", note: "Test numbers until your CRM is connected" },
];
GOAL_STEPS.revenue = REV_STEPS;
GOAL_STEPS.meetings = REV_STEPS.filter((x) => x.id !== "g.rev.content");
export const goalStepOf = (id: string) => (Object.values(GOAL_STEPS).flat()).find((s) => s.id === id);

/** What making the plan usually costs, said before it runs. */
export const PLAN_COST: Record<GoalKind, string> = { followers: "about $4", ads: "about $2", influencers: "about $40 (20 launches)", revenue: "about $3", meetings: "about $3", custom: "free" };

/** A deterministic 0..1 from a string (recorded numbers that stay the same between runs). */
function seeded(key: string) { let h = 2166136261; for (const c of key) h = Math.imul(h ^ c.charCodeAt(0), 16777619); return () => { h = Math.imul(h ^ (h >>> 15), 2246822507); h = Math.imul(h ^ (h >>> 13), 3266489909); return ((h ^= h >>> 16) >>> 0) / 4294967296; }; }
const daysBetween = (a: string, b: string) => Math.round((Date.parse(b) - Date.parse(a)) / 86400000);

/** The plan from the research. `company` is what the company sells (for topics); `test` marks recorded research. */
// Which step each part of the plan (and each research finding) comes from: drop the step, drop that part.
const PART_STEP: Record<string, GoalStepId> = {
  topics: "g.plan.content", cadence: "g.plan.content", target: "g.plan.content", make: "g.make.posts", comments: "g.todo.comments", ads: "g.ads.grow",
  split: "g.ads.split", keywords: "g.research.keywords", creatives: "g.make.meta", remarketing: "g.make.remarketing", rules: "g.review.ads",
  launches: "g.src.launches", people: "g.src.boosters", message: "g.todo.rateAsk", batches: "g.todo.rateAsk", pick: "g.pick.budget",
  funnel: "g.rev.math", accounts: "g.rev.accounts", outreach: "g.rev.outbound", abm: "g.rev.abm", content: "g.rev.content", weekly: "g.review.revenue",
};
const RESEARCH_STEP: Record<GoalKind, GoalStepId[]> = {
  followers: ["g.research.content", "g.research.content", "g.research.content"],
  ads: ["g.research.keywords", "g.make.meta", "g.check.tags"],
  influencers: ["g.src.launches", "g.src.boosters", "g.sheet.prices"],
  revenue: ["g.rev.accounts", "g.rev.outbound", "g.rev.math"],
  meetings: ["g.rev.accounts", "g.rev.outbound", "g.rev.math"],
  custom: [],
};
/** The plan from the research, made from the playbook's own steps (`steps`: the step ids it has, in order). Parts whose
 *  step was removed are left out; steps added from anywhere become parts of the plan too. */
export function makePlan(g: Goal, o: { company: string; offer: string; buyers: string; now: Date; test: boolean; steps?: string[] }): GoalPlan {
  const plan = basePlan(g, o);
  if (!o.steps) return plan;
  const has = new Set(o.steps);
  const research = plan.research.filter((_, i) => has.has(RESEARCH_STEP[g.kind][i]!));
  const items = plan.items.filter((it) => !PART_STEP[it.key] || has.has(PART_STEP[it.key]!));
  const own = new Set(GOAL_STEPS[g.kind].map((x) => x.id as string));
  let k = 0;
  for (const id of o.steps.filter((x) => !own.has(x))) {
    const st = goalStepOf(id) ?? EXTRA_STEPS.find((x) => x.id === id);
    // Any goal: every play is a part of the plan, numbered; other goals list added steps under "Also".
    if (st) items.push({ key: `also-${id}`, label: g.kind === "custom" ? `Step ${++k}` : "Also", line: st.label + ("line" in st && st.line ? `: ${String(st.line).charAt(0).toLowerCase()}${String(st.line).slice(1)}` : ""), agent: (["chief", "linkedin", "creatives", "ads", "search", "pr", "outbound", "abm", "newsletter"].includes(st.agent) ? st.agent : "chief") as GoalAgent });
  }
  let split = plan.split;
  if (split) {
    const total = split.reduce((n, x) => n + x.daily, 0);
    const kept = split.filter((x) => (x.campaign !== "Meta · new audience" || has.has("g.make.meta")) && (x.campaign !== "Meta · remarketing video" || has.has("g.make.remarketing")) && (!x.campaign.startsWith("Google") || has.has("g.research.keywords")));
    const sum = kept.reduce((n, x) => n + x.daily, 0);
    split = kept.map((x) => ({ ...x, daily: Math.round((x.daily / (sum || 1)) * total * 100) / 100 }));
    const si = items.find((x) => x.key === "split");
    if (si) si.line = si.line.replace(/: .*?, 20% held back/, `: ${split.map((x) => `${x.campaign} ${money(x.daily)}/day`).join(", ")}, 20% held back`);
  }
  return { ...plan, research, items, ...(split ? { split } : {}) };
}
/** People-playbook steps added to a goal, by id and label; set by lib/playbooks.ts. */
export const EXTRA_STEPS: { id: string; label: string; agent: string; line?: string }[] = [];

function basePlan(g: Goal, o: { company: string; offer: string; buyers: string; now: Date; test: boolean }): GoalPlan {
  const at = o.now.toISOString();
  const days = g.by ? Math.max(7, daysBetween(iso(o.now), g.by)) : 90;
  if (g.kind === "custom") {
    // Its steps are the plays (added by makePlan); the plan says the pace and when it's checked.
    const weeks = Math.max(1, Math.round(days / 7));
    const left = Math.max(0, g.target - (g.start ?? 0));
    return { state: "ready", at, ...(o.test ? { test: true } : {}), cost: PLAN_COST.custom, research: [],
      items: [
        g.unit === "done" ? { key: "pace", label: "Pace", line: `${weeks} weeks${g.by ? ` to ${shortDate(g.by)}` : ""}: the plays run each week, checked daily`, agent: "chief" as GoalAgent }
          : { key: "pace", label: "Pace", line: `${paceWords(left, weeks, g.unit)} (${fmt(g.start ?? 0)} today → ${fmt(g.target)}${g.by ? ` by ${shortDate(g.by)}` : ""})`, agent: "chief" as GoalAgent },
        ...(g.budget ? [{ key: "budget", label: "Budget", line: `${money(g.budget)}: paid steps show their cost and wait for your yes`, agent: "chief" as GoalAgent }] : []),
      ] };
  }
  if (g.kind === "followers") {
    const weeks = Math.max(1, Math.round(days / 7));
    const start = g.start ?? Math.round(g.target * 0.18);
    const perWeek = Math.max(1, Math.ceil(Math.max(0, g.target - start) / weeks));
    const per = g.channels.map((c) => `${c} ${c === "X" ? "1 a day" : c === "LinkedIn" ? "4 a week" : "3 reels a week"}`).join(" · ");
    return {
      state: "ready", at, ...(o.test ? { test: true } : {}), cost: PLAN_COST.followers,
      research: [
        { title: `Short videos win`, line: `Screen-recorded how-tos got about 3× the replies of text posts in ${o.offer} topics (top 50 posts, last 30 days).` },
        { title: `Your buyers follow practitioners`, line: `${o.buyers} follow people who show the work, not brands: post from the founder's account first.` },
        { title: `Instagram is reels`, line: "B2B founders growing on Instagram post 3 reels a week; carousels repost to LinkedIn." },
      ],
      items: [
        { key: "topics", label: "Topics", line: `${o.offer}: the real work, behind the scenes, results with numbers`, agent: "chief" },
        { key: "cadence", label: "Posting", line: per, agent: "chief" },
        { key: "target", label: "Weekly target", line: `${fmt(perWeek)} new followers a week (${fmt(start)} today → ${fmt(g.target)}${g.by ? ` by ${shortDate(g.by)}` : ""})`, agent: "chief" },
        { key: "make", label: "Made each week", line: `${g.channels.includes("X") ? "7 posts and 2 videos for X, " : ""}${g.channels.includes("LinkedIn") ? "4 LinkedIn posts, " : ""}${g.channels.includes("Instagram") ? "3 reels" : ""}`.replace(/, $/, ""), agent: "creatives" },
        { key: "comments", label: "Engagement", line: "10 comments a day on posts your buyers read, drafted for you to post", agent: "linkedin" },
        ...(g.budget ? [{ key: "ads", label: "Ads", line: `${money(g.budget)} on follower ads from week 2, on the posts that already do best`, agent: "ads" as const }] : []),
      ],
    };
  }
  if (g.kind === "ads") {
    const budget = g.budget ?? 1000;
    const daily = budget * 0.8 / days;
    const google = g.channels.includes("Google"), meta = g.channels.includes("Meta");
    const split = [
      ...(google ? [{ campaign: "Google · high-intent keywords", daily: Math.round(daily * (meta ? 0.6 : 1) * 100) / 100 }] : []),
      ...(meta ? [{ campaign: "Meta · new audience", daily: Math.round(daily * (google ? 0.25 : 0.65) * 100) / 100 }, { campaign: "Meta · remarketing video", daily: Math.round(daily * (google ? 0.15 : 0.35) * 100) / 100 }] : []),
    ];
    return {
      state: "ready", at, ...(o.test ? { test: true } : {}), cost: PLAN_COST.ads, split,
      research: [
        { title: `Keywords`, line: `${o.offer} software, ${o.offer} tool, alternatives to the two biggest competitors: about $6 a click, 2,400 searches a month together.` },
        { title: `Competitors' Meta ads`, line: "Their longest-running ads are short product videos with one number on screen." },
        { title: `Conversion tags`, line: "Google Ads and Meta tags weren't seen on the site yet: the setup checks them first." },
      ],
      items: [
        { key: "split", label: "Budget", line: `${money(budget)} over ${days} days: ${split.map((s) => `${s.campaign} ${money(s.daily)}/day`).join(", ")}, 20% held back for what works`, agent: "ads" },
        ...(google ? [{ key: "keywords", label: "Google keywords", line: `5 exact-match keywords on ${o.offer}, competitors' names only with your yes`, agent: "search" as const }] : []),
        ...(meta ? [{ key: "creatives", label: "Meta ads", line: "3 ads: a 15-second product video, a customer number, a before/after", agent: "creatives" as const },
          { key: "remarketing", label: "Remarketing", line: "One 20-second video for people who visited in the last 30 days", agent: "creatives" as const }] : []),
        { key: "rules", label: "Daily review", line: "Budget moves only after 5 days and 10 conversions; never more than 30% a day; you approve each", agent: "ads" },
      ],
    };
  }
  if (g.kind === "revenue" || g.kind === "meetings") {
    const f = funnel(g, o.now);
    const accounts = Math.ceil(f.meetings / 0.03 / 4), perWeek = Math.ceil(f.meetings / Math.max(1, f.weeks));
    const b = g.budget ?? 0;
    return {
      state: "ready", at, ...(o.test ? { test: true } : {}), cost: PLAN_COST[g.kind],
      research: [
        { title: "Who buys", line: `${o.buyers}: about 1,800 companies fit your ICPs in the US; about 240 showed buying signals in the last 90 days.` },
        { title: "What books meetings", line: "Outbound to accounts with a signal books about 1.5% of people reached; ABM on the top 50 accounts lifts that 2–3×." },
        { title: "Your numbers", line: f.lines.join(" · ") },
      ],
      items: [
        { key: "funnel", label: "The math", line: f.lines.join(" → "), agent: "chief" },
        { key: "weekly", label: "Weekly target", line: `${fmt(perWeek)} meetings a week for ${f.weeks} weeks`, agent: "chief" },
        { key: "accounts", label: "Accounts", line: `${fmt(accounts)} accounts with 4 people each, signal accounts first`, agent: "outbound" },
        { key: "outreach", label: "Outbound", line: "3 emails and 2 LinkedIn to-dos per person over 3 weeks; each email waits for your yes", agent: "outbound" },
        { key: "abm", label: "ABM", line: `The top 50 accounts: LinkedIn ads and a 1:1 page each${b ? ` (${money(Math.round(b * 0.4))} of the budget)` : ""}`, agent: "abm" },
        ...(g.kind === "revenue" ? [{ key: "content", label: "Search", line: `2 pages a month on what ${o.buyers.toLowerCase()} search before they buy ${o.offer}`, agent: "search" as const }] : []),
        ...(b ? [{ key: "split", label: "Budget", line: `${money(b)}: data and outbound ${money(Math.round(b * 0.3))}, ABM ${money(Math.round(b * 0.4))}, content ${money(Math.round(b * 0.15))}, ${money(Math.round(b * 0.15))} held back for what works`, agent: "chief" as const }] : []),
      ],
    };
  }
  const launches = 20;
  return {
    state: "ready", at, ...(o.test ? { test: true } : {}), cost: PLAN_COST.influencers,
    research: [
      { title: `Launches like yours`, line: `${launches} launches from the launch-video directory in ${o.offer} and dev tools, last 6 months, over 100k views. Change the list before anything is read.` },
      { title: `Who boosted them`, line: "About 1,100 people quoted or reposted them; about 700 have over 5,000 followers." },
      { title: `What they charge`, line: "Typical asks seen in replies: $100–$500 a post; quote posts cost less than threads." },
    ],
    items: [
      { key: "launches", label: "Launches", line: `${launches} launches like yours (or pick your own)`, agent: "pr" },
      { key: "people", label: "People", line: `Everyone who quoted or reposted them, with followers and bio; ${fmt(g.target)} asked for a price`, agent: "pr" },
      { key: "message", label: "The ask", line: "A short note per person: what you launch, when, and a link to share their price", agent: "pr" },
      { key: "batches", label: "Sending", line: "You send 50 a day from a to-do (X lets no tool send mass DMs)", agent: "pr" },
      { key: "pick", label: "Pick", line: g.budget ? `When prices are in: the best set within ${money(g.budget)}` : "When prices are in: the best set within your budget", agent: "chief" },
    ],
  };
}

/** Recorded daily numbers until the customer's accounts are connected (labelled "Test numbers" on screen). */
export function testProgress(g: Goal, pbId: string, start: string, today: string): { day: string; value: number }[] {
  const r = seeded(`${pbId}:${g.kind}`);
  const n = Math.max(1, Math.min(60, daysBetween(start, today) + 1));
  const out: { day: string; value: number }[] = [];
  let v = g.kind === "followers" ? g.start ?? Math.round(g.target * 0.18) : g.kind === "revenue" || g.kind === "custom" ? g.start ?? 0 : 0;
  for (let i = 0; i < n; i++) {
    const d = new Date(Date.parse(start) + i * 86400000);
    if (i > 0 && g.kind === "custom") { const per = (g.target - (g.start ?? 0)) / Math.max(7, g.by ? daysBetween(start, g.by) : 90); v += r() < 0.4 ? 0 : Math.round(per * (0.6 + r() * 1.6) * 10) / 10; out.push({ day: iso(d), value: Math.min(g.target, Math.floor(v)) }); continue; }
    if (i > 0 && (g.kind === "revenue" || g.kind === "meetings")) { const f = funnel(g, new Date(start)); v += g.kind === "meetings" ? Math.round((f.meetings / Math.max(7, f.weeks * 7)) * (0.5 + r())) : r() < 0.12 ? (g.dealSize ?? 25000) : 0; out.push({ day: iso(d), value: v }); continue; }
    if (i > 0) v += g.kind === "followers" ? Math.round((g.target * 0.82) / 120 * (0.55 + r() * 0.5)) : g.kind === "ads" ? Math.round(r() * 2.2) : Math.round(18 + r() * 30);
    out.push({ day: iso(d), value: Math.min(v, g.kind === "followers" ? g.target : 1e9) });
  }
  return out;
}

/** The daily review: progress against the goal → what to change, each with the reason. */
/** What the review sees beyond the progress: influencer prices in; an ads goal's real spend and campaigns (warehouse). */
export type ReviewSeen = { prices?: number; ads?: { spent: number; campaigns: { campaign: string; platform: "Google" | "Meta"; spend: number; conversions: number; days: number }[] } };
/** The goal is met: the latest number reaches the target ("done" goals: marked done). Its daily review stops then
 *  and the playbook asks what's next. */
export const goalReached = (g: Pick<Goal, "progress" | "target" | "unit">) => (g.progress?.at(-1)?.value ?? 0) >= (g.unit === "done" ? 1 : g.target || Infinity);
export function reviewGoal(g: Goal, pbId: string, today: string, seen?: ReviewSeen): GoalReview {
  const p = g.progress ?? [];
  const now = p.at(-1)?.value ?? 0;
  const days = p.length;
  const by = g.by ?? today;
  const left = Math.max(1, daysBetween(today, by));
  const moves: GoalMove[] = [];
  if (g.kind === "followers") {
    const weekAgo = p.at(-8)?.value ?? p[0]?.value ?? now;
    const week = now - weekAgo;
    const need = Math.ceil((g.target - now) / left * 7);
    const line = `${fmt(now)} of ${fmt(g.target)} · +${fmt(week)} this week · ${fmt(need)} a week needed`;
    if (week < need) moves.push({ key: `behind-${today}`, kind: "behind", title: `Behind by ${fmt(need - week)} this week: 2 more short videos on ${g.channels[0]}`, why: `Videos brought most new followers this week; text posts brought few. ${left} days left.`, action: { job: "goal.addDrafts", input: { id: pbId, what: `2 short videos for ${g.channels[0]}` }, label: "Make 2 more videos" } });
    else moves.push({ key: `ahead-${today}`, kind: "ahead", title: `Ahead by ${fmt(week - need)} this week`, why: "Keep the posting days; nothing to change." });
    if (g.budget && days >= 7) moves.push({ key: `ads-${Math.floor(days / 7)}`, kind: "budget", title: `Put $${Math.round(g.budget / 10)} behind this week's best post`, why: "It got 3× the follows of the week's average; ads on proven posts cost less per follower.", action: { job: "goal.boost", input: { id: pbId, amount: Math.round(g.budget / 10) }, label: `Boost it for $${Math.round(g.budget / 10)}` } });
    return { day: today, line, moves };
  }
  if (g.kind === "ads") {
    const split = g.plan?.split ?? [];
    const real = seen?.ads;
    const spent = real ? Math.round(real.spent) : Math.round(split.reduce((a, s) => a + s.daily, 0) * days);
    const line = `${fmt(now)} ${g.unit} · ${money(spent)} spent of ${money(g.budget ?? 0)} · ${now ? `${money(Math.round(spent / now))} each` : "none yet"}`;
    if (days < 5 || now < 10) { moves.push({ key: `learning-${today}`, kind: "learning", title: "Still learning: no budget moves yet", why: `Moves start after 5 days and 10 ${g.unit} (day ${days}, ${now} so far), so one good day doesn't move money.` }); return { day: today, line, moves }; }
    if (real && g.budget && spent >= g.budget) moves.push({ key: `spent-${today}`, kind: "budget", title: `The ${money(g.budget)} is spent`, why: `${money(spent)} spent so far across ${real.campaigns.length} campaigns: pause them or add budget in the ad accounts.` });
    const r = seeded(`${pbId}:cpa:${Math.floor(days / 3)}`);
    // Real campaigns (spend in the last days, cost per conversion from their own numbers), or the plan's split on test numbers.
    const cpa = (real
      ? real.campaigns.filter((c) => c.spend >= 20 && c.days >= 3).map((c) => ({ campaign: c.campaign, daily: Math.round((c.spend / Math.max(1, c.days)) * 100) / 100, cpa: c.conversions ? Math.round((c.spend / c.conversions) * 100) / 100 : Infinity }))
      : split.map((s) => ({ ...s, cpa: Math.round((18 + r() * 60) * 100) / 100 }))).sort((a, b) => a.cpa - b.cpa);
    const best = cpa[0], worst = cpa.at(-1);
    if (best && worst && best.campaign !== worst.campaign && worst.cpa > best.cpa * 1.5) {
      const amt = Math.max(1, Math.round(Math.min(worst.daily * 0.3, worst.daily - 1)));
      moves.push({ key: `move-${today}`, kind: "budget", title: `Move ${money(amt)}/day from ${worst.campaign} to ${best.campaign}`, why: `${Number.isFinite(worst.cpa) ? `${money(worst.cpa)} per ${g.unit.replace(/s$/, "")} there` : `${money(Math.round(worst.daily * 3))}+ spent there with no ${g.unit} yet`} vs ${money(best.cpa)}; never more than 30% a day.`, action: { job: "goal.moveBudget", input: { id: pbId, from: worst.campaign, to: best.campaign, amount: amt }, label: `Move ${money(amt)}/day` } });
    } else moves.push({ key: `steady-${today}`, kind: "note", title: "Keep the split", why: "Costs per conversion are close; nothing to move today." });
    return { day: today, line, moves };
  }
  if (g.kind === "custom") {
    const next = g.plan?.items.find((x) => x.key.startsWith("also-"));
    if (g.unit === "done") return { day: today, line: now >= 1 ? (left > 0 ? `Done with ${left} days to spare` : "Done") : `Not done yet · ${left} days left`, moves: [{ key: `week-${Math.floor(days / 7)}`, kind: "note", title: now >= 1 ? "Goal reached" : next ? `This week: ${next.line.split(":")[0]}` : "Log where it stands", why: now >= 1 ? "Well done. What's next is at the top of the playbook." : "The plays run each week; mark it done when it is." }] };
    const weekAgo = p.at(-8)?.value ?? g.start ?? p[0]?.value ?? now;
    const week = now - weekAgo, need = Math.max(0, Math.ceil(((g.target - now) / left) * 7));
    const line = `${fmt(now)} of ${fmt(g.target)} ${g.unit} · +${fmt(week)} this week · ${fmt(need)} a week needed`;
    if (now >= g.target) moves.push({ key: `done-${today}`, kind: "ahead", title: "Goal reached", why: "Well done. What's next is at the top of the playbook." });
    else if (week < need && days >= 7) moves.push({ key: `behind-${today}`, kind: "behind", title: `Behind by ${fmt(need - week)} this week${next ? `: run ${next.line.split(":")[0]!.toLowerCase()} again` : ""}`, why: `${left} days left at ${fmt(need)} a week.`, ...(next ? { action: { job: "goal.addDrafts", input: { id: pbId, what: next.line.split(":")[0] }, label: "Run it again" } } : {}) });
    else if (days >= 7) moves.push({ key: `ahead-${today}`, kind: "ahead", title: `On pace: +${fmt(week)} this week`, why: "Keep the plays as they are; nothing to change." });
    else moves.push({ key: `learning-${today}`, kind: "learning", title: "First week: no changes yet", why: "Moves start after a week of numbers." });
    return { day: today, line, moves };
  }
  if (g.kind === "revenue" || g.kind === "meetings") {
    const f = funnel(g, new Date(Date.parse(p[0]?.day ?? today)));
    const need = Math.ceil(f.meetings / Math.max(1, f.weeks));
    const r = seeded(`${pbId}:meet:${days}`);
    const week = Math.round(need * (0.55 + r() * 0.7));
    const line = `${goalNum(g, now)} of ${goalNum(g, g.target)}${g.kind === "revenue" ? ` ${g.unit}` : ""} · ${fmt(week)} meetings this week · ${fmt(need)} a week needed`;
    if (week < need) moves.push({ key: `behind-${today}`, kind: "behind", title: `Behind by ${fmt(need - week)} meetings this week: add 100 signal accounts to outbound`, why: `Signal accounts book about 2× the meetings of the rest. ${left} days left.`, action: { job: "goal.addDrafts", input: { id: pbId, what: "100 signal accounts in outbound" }, label: "Add 100 accounts" } });
    else moves.push({ key: `ahead-${today}`, kind: "ahead", title: `Ahead by ${fmt(week - need)} meetings this week`, why: "Keep the outreach as it is; nothing to change." });
    return { day: today, line, moves };
  }
  const prices = seen?.prices ?? Math.round(now * 0.31);
  const line = `${fmt(now)} of ${fmt(g.target)} asked · ${fmt(prices)} quoted a price`;
  moves.push({ key: `batch-${today}`, kind: "note", title: "Send today's DMs on X", why: "A few more each day while your X account warms up, then 30–50 a day; replies come in over 2–3 days.", action: { job: "goal.rateBatch", input: { id: pbId }, label: "Ready today's DMs" } });
  if (prices >= 30) moves.push({ key: `pick-${Math.floor(now / 200)}`, kind: "pick", title: g.budget ? `Pick who to pay within ${money(g.budget)}` : "Pick who to pay", why: `${fmt(prices)} prices are in: enough to compare cost per 1,000 followers.`, action: { job: "goal.pick", input: { id: pbId }, label: "Show the picks" } });
  return { day: today, line, moves };
}

/** Starting points for goals (the New playbook page lists them under the people ones). */
export const GOAL_EXAMPLES: { name: string; text: string }[] = [
  { name: msg("Reach $10M in revenue"), text: "Get to $10M in revenue." },
  { name: msg("Grow to 50k followers"), text: "Reach 50k followers across X, LinkedIn and Instagram by June 30. Find the right topics, make the right videos, comment and engage where our buyers are. $2,000 for ads if it helps." },
  { name: msg("Get more from $1,000 in ads"), text: "Spend $1,000 on ads in 30 days: the right Google keywords, the right Meta creatives and a remarketing video. Check every day what's working and move the budget." },
  { name: msg("Get booked on 20 podcasts"), text: "Get on 20 podcasts by June." },
  { name: msg("Find influencers for a launch"), text: "Find influencers who quoted and reposted launches like ours on X, ask 1,000 of them for their price, and pick who to pay within $5,000." },
];

// ── Is it possible ─────────────────────────────────────────────────────────────────────────────────
// The usual B2B numbers, said on screen in the hover. Replaced by the customer's own rates once the CRM is connected.
const B2B = { win: 0.2, meetToOpp: 0.5, perMeeting: 400, cycleDays: 90, repWeek: 8, perFollower: 2.5, perConversion: 55, perPost: 250, priceReply: 0.31 };
const nice = (n: number) => { const p = 10 ** Math.max(0, Math.floor(Math.log10(Math.max(1, n))) - 1); return Math.ceil(n / p) * p; };
const daysTo = (now: Date, by?: string, dflt = 365) => (by ? Math.max(1, daysBetween(iso(now), by)) : dflt);
const plusDays = (now: Date, n: number) => { const d = new Date(now); d.setUTCDate(d.getUTCDate() + Math.ceil(n)); return iso(d); };

/** Revenue or meetings → deals, opportunities, meetings, money, weeks. */
function funnel(g: Goal, now: Date) {
  const deal = g.dealSize || 25000;
  const need = g.kind === "revenue" ? Math.max(0, g.target - (g.start ?? 0)) : 0;
  const pipeline = g.kind === "revenue" && g.unit === "pipeline";
  const deals = g.kind === "meetings" ? 0 : Math.ceil(need / deal / (pipeline ? 1 / B2B.win : 1));
  const opps = g.kind === "meetings" ? 0 : pipeline ? Math.ceil(need / deal) : Math.ceil(deals / B2B.win);
  const meetings = g.kind === "meetings" ? g.target : Math.ceil(opps / B2B.meetToOpp);
  const days = daysTo(now, g.by);
  const window = g.kind === "revenue" && !pipeline ? days - B2B.cycleDays : days;
  const weeks = Math.max(1, Math.round(window / 7));
  const lines = g.kind === "meetings" ? [`${fmt(meetings)} meetings`, `about ${money(nice(meetings * B2B.perMeeting))}`] : pipeline
    ? [`${money(need)} pipeline`, `${fmt(opps)} opportunities at ${short$(deal)}`, `${fmt(meetings)} meetings`, `about ${money(nice(meetings * B2B.perMeeting))}`]
    : [`${money(need)} new revenue`, `${fmt(deals)} deals at ${short$(deal)}`, `${fmt(opps)} opportunities`, `${fmt(meetings)} meetings`, `about ${money(nice(meetings * B2B.perMeeting))}`];
  return { deal, need, deals, opps, meetings, cost: meetings * B2B.perMeeting, days, window, weeks, lines, pipeline };
}

/** The questions a goal still needs before it can be checked and planned: only what wasn't said, at most 4. */
export function goalQuestions(text: string, now = new Date()): GoalQuestion[] {
  const g = readGoalWords(text, now);
  if (!g) return [];
  const { rest, f } = fields(text);
  const saidBy = !!(f.by && fieldDate(f.by, now)) || !!dateIn(rest, now);
  const q: GoalQuestion[] = [];
  const by = (ask: string): GoalQuestion => ({ key: "by", ask, field: FIELDS.by, placeholder: "by June 30, or in 9 months", picks: [{ label: "In 3 months", value: "in 3 months" }, { label: "In 6 months", value: "in 6 months" }, { label: "In 12 months", value: "in 12 months" }] });
  const $ = (n: number) => ({ label: short$(nice(n)), value: money(nice(n)) });
  if (g.kind === "revenue") {
    if (g.start === undefined) q.push({ key: "start", ask: g.unit === "pipeline" ? "How much pipeline is open today?" : "What's your revenue today (yearly)?", field: FIELDS.start, placeholder: "$2M", picks: [{ label: "None yet", value: "$0" }, $(g.target * 0.1), $(g.target * 0.3), $(g.target * 0.5)] });
    if (!g.dealSize) q.push({ key: "dealSize", ask: "What's a usual deal worth (first year)?", field: FIELDS.dealSize, placeholder: "$30,000", picks: [$(5000), $(25000), $(100000)] });
    if (!saidBy) q.push(by("By when?"));
    if (g.budget === undefined) { const n = Math.max(1, g.target - (g.start ?? 0)); q.push({ key: "budget", ask: "What budget are you willing to spend on getting there?", field: FIELDS.budget, placeholder: "$150,000", picks: [$(n * 0.01), $(n * 0.03), $(n * 0.08)] }); }
  } else if (g.kind === "meetings") {
    if (!saidBy) q.push(by("By when?"));
    if (g.budget === undefined) q.push({ key: "budget", ask: "What budget are you willing to spend?", field: FIELDS.budget, placeholder: "$20,000", picks: [$(g.target * 150), $(g.target * 400), $(g.target * 800)] });
  } else if (g.kind === "followers") {
    if (g.handles === undefined) q.push({ key: "handles", ask: `Which accounts should I count each day? Your ${g.channels.length > 1 ? `${g.channels.slice(0, -1).join(", ")} and ${g.channels.at(-1)}` : g.channels[0]} handles or links.`, field: FIELDS.handles, placeholder: "@fernway on X, linkedin.com/company/fernway, @fernway on Instagram", picks: [{ label: "Skip: I'll log the numbers", value: "none" }] });
    if (g.start === undefined) q.push({ key: "start", ask: "How many followers do you have today, all together?", field: FIELDS.start, placeholder: "4,000", picks: [{ label: "Under 1k", value: "500" }, { label: "5k", value: "5000" }, { label: "15k", value: "15000" }] });
    if (!saidBy) q.push(by("By when?"));
    if (g.budget === undefined) q.push({ key: "budget", ask: "Any budget for ads to speed it up?", field: FIELDS.budget, placeholder: "$2,000", picks: [{ label: "No ads", value: "none" }, $(1000), $(5000)] });
  } else if (g.kind === "ads") {
    if (!/conversions?|leads?|sign-?ups?|demos?|trials?|downloads?/i.test(rest) && !f.target) q.push({ key: "target", ask: "How many leads or sign-ups do you want from it?", field: FIELDS.target, placeholder: "25", picks: [0.5, 1, 1.5].map((x) => { const n = Math.max(1, Math.round(((g.budget ?? 1000) / B2B.perConversion) * x)); return { label: `${n}`, value: `${n}` }; }) });
    if (!saidBy) q.push(by("Over how long?"));
  } else if (g.kind === "custom") {
    if (g.unit !== "done" && g.start === undefined) q.push({ key: "start", ask: `Where are you today: any ${g.unit} so far? Pick "None yet" or type the number.`, field: FIELDS.start, placeholder: "3", picks: [{ label: "None yet", value: "0" }] });
    if (!saidBy) q.push(by("By when?"));
    if (g.budget === undefined) q.push({ key: "budget", ask: "Do you have a budget for it? Most of these plays cost cents; paid ads or sponsors cost more. Type an amount, or:", field: FIELDS.budget, placeholder: "$1,000", picks: [{ label: "No budget", value: "none" }] });
  } else {
    if (g.budget === undefined) q.push({ key: "budget", ask: "How much can you pay influencers in all?", field: FIELDS.budget, placeholder: "$5,000", picks: [$(2000), $(5000), $(10000)] });
    if (!saidBy) q.push({ ...by("When do you launch?"), picks: [{ label: "In 2 weeks", value: "in 2 weeks" }, { label: "In a month", value: "in 1 month" }, { label: "In 2 months", value: "in 2 months" }] });
  }
  return q.slice(0, 4);
}

/** Is it possible with this budget and date, from the usual B2B numbers; and if not, the options, each one click. */
export function checkGoal(g: Goal, now = new Date()): GoalCheck | undefined {
  if (g.kind === "custom") return undefined; // checked against the plays picked for it (coverCheck)
  const verdict = (r: number): GoalCheck["verdict"] => (r >= 1 ? "possible" : r >= 0.5 ? "stretch" : "no");
  if (g.kind === "revenue" || g.kind === "meetings") {
    if (g.budget === undefined || !g.by || (g.kind === "revenue" && (g.start === undefined || !g.dealSize))) return undefined;
    const f = funnel(g, now);
    const assumptions = `Usual B2B numbers: ${Math.round(B2B.win * 100)}% of opportunities win, half of first meetings become opportunities, about ${money(B2B.perMeeting)} a meeting, deals take about ${B2B.cycleDays} days`;
    if (f.need === 0 && g.kind === "revenue") return { verdict: "possible", line: "You're there already: aim higher?", math: [], options: [], assumptions };
    if (f.window < 14) {
      const later = plusDays(now, B2B.cycleDays + Math.max(60, (f.meetings / 20) * 7));
      return { verdict: "no", line: `Tight on time: deals usually take about ${B2B.cycleDays} days to close, which leaves ${Math.max(0, f.window)} days before ${shortDate(g.by)} to book the meetings.`, math: f.lines, assumptions,
        options: [{ label: `By ${shortDate(later)} instead`, say: `${FIELDS.by}: ${later}` }, ...(f.pipeline ? [] : [{ label: `${short$(f.need)} in pipeline by ${shortDate(g.by)}`, say: `${FIELDS.target}: ${money(g.target)} pipeline` }])] };
    }
    const pace = Math.ceil(f.meetings / f.weeks), reps = Math.ceil(pace / B2B.repWeek);
    const r = g.budget / Math.max(1, f.cost);
    const v = verdict(r);
    const reach = g.kind === "meetings" ? Math.floor(g.budget / B2B.perMeeting) : Math.floor((g.budget / B2B.perMeeting) * B2B.meetToOpp * (f.pipeline ? 1 : B2B.win)) * f.deal;
    const math = [...f.lines, `${fmt(pace)} meetings a week for ${f.weeks} weeks${reps > 1 ? `: about ${fmt(reps)} sales reps' calendars` : ""}`];
    const line = v === "possible" ? `Doable: it usually takes about ${short$(nice(f.cost))} and you have ${short$(g.budget)}.`
      : v === "stretch" ? `Within reach, but tight: it usually takes about ${short$(nice(f.cost))} and you have ${short$(g.budget)}.`
      : `A big jump for ${short$(g.budget)}: getting there usually takes about ${short$(nice(f.cost))}.`;
    const options = v === "possible" ? [] : [
      { label: `Spend ${short$(nice(f.cost))}`, say: `${FIELDS.budget}: ${money(nice(f.cost))}` },
      ...(reach < 1 ? [] : g.kind === "meetings" ? [{ label: `Aim for ${fmt(reach)} meetings`, say: `${FIELDS.target}: ${reach}` }] : reach < f.need * 0.05 ? [] : [{ label: `Aim for ${short$((g.start ?? 0) + reach)}${f.pipeline ? " pipeline" : ""} first`, say: `${FIELDS.target}: ${money((g.start ?? 0) + reach)}${f.pipeline ? " pipeline" : ""}` }]),
      ...(g.kind === "revenue" ? [{ label: `Go after bigger deals (${short$(f.deal * 3)})`, say: `${FIELDS.dealSize}: ${money(f.deal * 3)}` }] : []),
    ];
    return { verdict: v, line, math, options, assumptions };
  }
  if (g.kind === "followers") {
    if (g.start === undefined || !g.by) return undefined;
    const weeks = Math.max(1, daysTo(now, g.by) / 7), need = Math.max(0, g.target - g.start);
    const organic = Math.max(1, g.channels.length) * Math.max(100, g.start * 0.015);
    const paid = (g.budget ?? 0) / B2B.perFollower;
    const reach = Math.round(organic * weeks + paid);
    const v = need === 0 ? "possible" : verdict(reach / need);
    const later = plusDays(now, Math.max(0, need - paid) / organic * 7);
    return { verdict: v, assumptions: `Usual B2B numbers: about ${fmt(Math.round(organic / Math.max(1, g.channels.length)))} new followers a week per network posting daily, about ${money(B2B.perFollower)} a follower from ads`,
      line: v === "possible" ? `Doable: about ${fmt(reach)} new followers by then; you need ${fmt(need)}.` : `${v === "stretch" ? "Within reach, but tight" : "A big jump"}: posting and ads usually bring about ${fmt(reach)} new followers by ${shortDate(g.by)}; the goal needs ${fmt(need)}.`,
      math: [`${fmt(Math.round(organic))} a week from posting`, `${fmt(Math.round(paid))} from ${money(g.budget ?? 0)} of ads`, `${fmt(Math.round(weeks))} weeks`],
      options: v === "possible" ? [] : [
        { label: `Add ${short$(nice((need - organic * weeks - paid) * B2B.perFollower + (g.budget ?? 0)))} for ads`, say: `${FIELDS.budget}: ${money(nice((need - organic * weeks - paid) * B2B.perFollower + (g.budget ?? 0)))}` },
        { label: `By ${shortDate(later)} instead`, say: `${FIELDS.by}: ${later}` },
        { label: `Aim for ${fmt(nice(g.start + reach))}`, say: `${FIELDS.target}: ${nice(g.start + reach)}` },
      ] };
  }
  if (g.kind === "ads") {
    const b = g.budget ?? 0, exp = Math.floor(b / B2B.perConversion), v = verdict(exp / Math.max(1, g.target));
    return { verdict: v, assumptions: `Usual B2B numbers: about ${money(B2B.perConversion)} a lead or sign-up on Google and Meta`, math: [`${money(b)} ÷ about ${money(B2B.perConversion)} each = about ${fmt(exp)}`],
      line: v === "possible" ? `Doable: about ${fmt(exp)} ${g.unit} from ${money(b)}.` : `${v === "stretch" ? "Within reach, but tight" : "A big jump"}: ${money(b)} usually brings about ${fmt(exp)} ${g.unit}; you want ${fmt(g.target)}.`,
      options: v === "possible" ? [] : [{ label: `Spend ${short$(nice(g.target * B2B.perConversion))}`, say: `${FIELDS.budget}: ${money(nice(g.target * B2B.perConversion))}` }, { label: `Aim for ${fmt(exp)}`, say: `${FIELDS.target}: ${exp}` }] };
  }
  if (g.budget === undefined) return undefined;
  const posts = Math.floor(g.budget / B2B.perPost), prices = Math.round(g.target * B2B.priceReply), v: GoalCheck["verdict"] = posts >= 4 ? "possible" : posts >= 1 ? "stretch" : "no";
  return { verdict: v, assumptions: `Usual numbers: about ${money(B2B.perPost)} a post, about ${Math.round(B2B.priceReply * 100)}% reply with a price`, math: [`${fmt(g.target)} asked → about ${fmt(prices)} prices`, `${money(g.budget)} ÷ about ${money(B2B.perPost)} = about ${fmt(posts)} posts`],
    line: v === "possible" ? `Doable: about ${fmt(posts)} paid posts from ${money(g.budget)}.` : `${v === "stretch" ? "Within reach, but tight" : "A small budget"}: about ${fmt(posts)} paid posts from ${money(g.budget)}.`,
    options: v === "possible" ? [] : [{ label: "Spend $2,500", say: `${FIELDS.budget}: $2,500` }] };
}

/** Any goal: can the agents do it, from the plays picked for it. `steps` are the picked steps' can-do marks and names. */
export function coverCheck(g: Goal, steps: { name: string; can: "yes" | "partly" | "no"; agent?: string; why?: string }[], now = new Date()): GoalCheck {
  const yes = steps.filter((x) => x.can === "yes"), partly = steps.filter((x) => x.can === "partly"), no = steps.filter((x) => x.can === "no");
  const agents = [...new Set([...yes, ...partly].map((x) => x.agent).filter(Boolean))].map((a) => AGENT_NAMES[a as PlayAgent] ?? a);
  const weeks = Math.max(1, Math.round(daysTo(now, g.by, 90) / 7));
  // The pace in words ("That's about one a week until Jun 28"), not a sum.
  const left = Math.max(0, g.target - (g.start ?? 0)), perWeek = left / weeks;
  const WORDS = ["", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];
  const say = (n: number) => WORDS[n] ?? fmt(n);
  const until = g.by ? `until ${shortDate(g.by)}` : "over the next 3 months";
  const pace = g.unit === "done" || !left ? "" : ` That's about ${paceWords(left, weeks, g.unit, say)} ${until}, ${perWeek >= 0.6 ? "a steady" : "an easy"} pace.`;
  const names = (xs: typeof steps) => list(xs.slice(0, 3).map((x) => x.name.charAt(0).toLowerCase() + x.name.slice(1)));
  const assumptions = "From the plays the agents run today; the weekly check shows if the pace holds";
  const list = (xs: string[]) => (xs.length < 2 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs.at(-1)}`);
  if (!yes.length && !partly.length) return { verdict: "no", line: `I can't run this one yet: none of our plays covers ${no[0] ? no[0].name.charAt(0).toLowerCase() + no[0].name.slice(1) : "it"}.`, math: [], options: [], assumptions };
  if (!no.length && !partly.length) return { verdict: "possible", line: `Good news: we can run all of this. ${list(agents)} would ${names(yes)}.${pace}`, math: [], options: [], assumptions };
  const gaps = [...no.map((x) => x.name), ...partly.map((x) => `${x.name} (${(x.why ?? "partly").split(" · ").at(-1)!.replace(/^./, (c) => c.toLowerCase())})`)];
  return { verdict: no.length > yes.length ? "no" : "stretch", line: `We can run most of this: ${list(agents)} would ${names([...yes, ...partly])}. What we can't do yet: ${list(gaps).replace(/^./, (c) => c.toLowerCase())}.${pace}`, math: [],
    options: [], assumptions };
}

/** "1 podcast", "3 podcasts": a count with its unit, singular for one. */
export const per = (n: number, unit: string) => `${fmt(n)} ${n === 1 ? unit.replace(/(?<=[^s])s$/, "") : unit}`;

/** The accounts a followers goal counts: X and Instagram handles, a LinkedIn company page. */
export type Handles = { X?: string; LinkedIn?: string; Instagram?: string };
/** "@fernway on X", "x.com/fernway", "instagram.com/fernway", "linkedin.com/company/fernway" → handles. */
export function readHandles(text: string): Handles {
  const h: Handles = {};
  const x = text.match(/(?:x|twitter)\.com\/(\w{1,15})\b/i)?.[1] ?? text.match(/@(\w{1,15})\s+(?:on|for)\s+(?:x|twitter)\b/i)?.[1];
  const ig = text.match(/instagram\.com\/([\w.]{1,30})/i)?.[1] ?? text.match(/@([\w.]{1,30})\s+(?:on|for)\s+(?:instagram|ig|insta)\b/i)?.[1];
  const li = text.match(/linkedin\.com\/company\/([\w-]{1,80})/i)?.[1];
  if (x && !/^(home|i|intent|search)$/i.test(x)) h.X = x;
  if (ig && !/^(p|reel|explore)$/i.test(ig)) h.Instagram = ig.replace(/\.$/, "");
  if (li) h.LinkedIn = li;
  return h;
}

/** The pace in words, the same in the check and the plan: "1 podcast a week", "1 podcast every 2 weeks". */
export function paceWords(left: number, weeks: number, unit: string, say: (n: number) => string = fmt): string {
  const perWeek = left / Math.max(1, weeks);
  const one = unit.replace(/(?<=[^s])s$/, "");
  if (perWeek >= 0.6) { const n = Math.max(1, Math.round(perWeek)); return `${say(n)} ${n === 1 ? one : unit} a week`; }
  return `${say(1)} ${one} every ${say(Math.max(2, Math.round(1 / perWeek)))} weeks`;
}
