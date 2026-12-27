// The agents' own messages on demo data (chief.inbox): what each agent noticed, by lane, with "While you were away";
// What I watch (chief.watchers, preview, set), the checked log, per-kind stats and steering in words. Kept in this tab.
import type { AgentKey, InboxAnswer, InboxRow, SuggestStat, Watcher, WatchLane } from "@/contracts/frame";
import { changed, page, registerDemo } from "./registry";

const LOADED = Date.now();
const ago = (min: number) => new Date(Date.now() - min * 60_000).toISOString();
const row = (r: Omit<InboxRow, "delivered" | "notify"> & { notify?: boolean }): InboxRow => ({ delivered: false, notify: false, ...r });

let rows: InboxRow[] = [
  row({ id: "s-abm", agent: "abm", kind: "abm.pricingVisits", lane: "now", at: ago(48), notify: true, wordsBy: "Claude",
    text: "Brightline Health viewed your pricing page twice this morning. Their deal has had no email or call for 16 days.",
    why: "Site visits at 9:12 and 9:40 · HubSpot: last touch Dec 8",
    story: { account: "Brightline Health", sources: ["Site visits", "HubSpot", "LinkedIn"] },
    button: { label: "Draft a follow-up to Dana Ruiz", action: "chief.suggestionDone", args: { id: "s-abm" } } }),
  row({ id: "in-robots", agent: "search", kind: "search.indexProblem", lane: "now", at: ago(95),
    text: "Search Console reports a new problem: \u201cBlocked by robots.txt\u201d on 14 pages, including /blog/clause-library. Those pages had 1,180 clicks last month.",
    why: "Search Console indexing report · first seen today",
    button: { label: "Show the 14 pages", action: "chief.suggestionDone", args: { id: "in-robots" } } }),
  row({ id: "in-unsubs", agent: "newsletter", kind: "newsletter.unsubSpike", lane: "next", at: ago(600),
    text: "Tuesday\u2019s issue had 14 unsubscribes, about 3\u00d7 your usual 5. Most came from the second link block.",
    why: "Newsletter · Dec 22 send to 4,210 people" }),
  row({ id: "in-pricing", agent: "search", kind: "search.pageClicks", lane: "next", at: ago(30), wordsBy: "Claude",
    text: "Clicks to /pricing fell 38% this week (412 \u2192 255), the second week down. It slipped from position 4 to 9 for \u201ccontract software pricing\u201d.",
    why: "Search Console · last 7 settled days against the 6 weeks before",
    button: { label: "Draft a refresh", action: "chief.suggestionDone", args: { id: "s-seo" } } }),
  row({ id: "in-northwind", agent: "chief", kind: "chief.together", lane: "next", at: ago(20), wordsBy: "Claude",
    text: "Northwind Legal showed up for three agents this week: 2 newsletter clicks, a demo-page visit and a reply to Outbound. I lined up one plan for them.",
    why: "Newsletter clicks Dec 21 · site visit Dec 23 · Outbound reply from Sam Ortiz Dec 23",
    story: { account: "Northwind Legal", sources: ["Newsletter", "Site visits", "Outbound"] },
    button: { label: "See the plan", action: "chief.suggestionDone", args: { id: "s-chief" } } }),
  row({ id: "in-cpl", agent: "ads", kind: "ads.cplUp", lane: "digest", at: ago(240),
    text: "Cost per lead on LinkedIn Ads rose 27% over 7 days ($148 \u2192 $188) on $1,240 spend.",
    why: "LinkedIn Ads · Dec 17\u201323 against the 4 weeks before" }),
];
/** Arrives about two minutes after the page opens, so a message typing itself out can be seen. */
const LATE = row({ id: "in-post", agent: "linkedin", kind: "linkedin.hotPost", lane: "now", at: new Date(LOADED + 110_000).toISOString(), notify: true,
  text: "Your Tuesday post passed 40 comments, 6 from target accounts. That\u2019s 3\u00d7 your usual.",
  why: "LinkedIn · 41 comments against 13 on a usual post",
  button: { label: "Draft a follow-up post", action: "chief.suggestionDone", args: { id: "s-li" } } });
let lateIn = false;
const AWAY = { since: ago(16 * 60), text: "While you were away: 3 things since last night. Brightline Health is the one to look at first.", ids: ["s-abm", "in-robots", "in-unsubs"] };
let awayShown = false;

function inbox() {
  if (!lateIn && Date.now() - LOADED > 110_000) { lateIn = true; rows = [...rows, LATE]; }
  return page({ away: awayShown ? null : AWAY }, rows);
}

const day = (n: number) => { const d = new Date(); d.setDate(d.getDate() + n); return d; };
const SAID: Record<InboxAnswer, () => { said: string; until?: string }> = {
  not_now: () => { const d = day(1); d.setHours(9, 0, 0, 0); return { said: "I'll bring this back tomorrow.", until: d.toISOString() }; },
  done: () => { const d = day(14); return { said: `Noted. I'll check how it went on ${d.toLocaleDateString("en-US", { month: "short", day: "numeric" })}.`, until: d.toISOString() }; },
  not_useful: () => ({ said: "I'll show fewer of these." }),
  wrong: () => ({ said: "Thanks. I've stopped this one and logged why." }),
};

const w = (x: Omit<Watcher, "score" | "demoted" | "on"> & Partial<Pick<Watcher, "score" | "demoted" | "on">>): Watcher => ({ on: x.lane !== "off", score: { acted: 0, dismissed: 0 }, demoted: false, ...x });
let watchers: Watcher[] = [
  w({ kind: "chief.together", agent: "chief", title: "Several agents see the same account", lane: "now", preview: { count: 9 }, score: { acted: 4, dismissed: 1 } }),
  w({ kind: "chief.staleWork", agent: "chief", title: "Open work untouched for 12 hours", lane: "digest", threshold: { value: 12, unit: "hours", label: "Open work untouched for 12 hours" }, preview: { count: 31 }, score: { acted: 6, dismissed: 5 } }),
  w({ kind: "search.pageClicks", agent: "search", title: "A page loses 20% of its clicks for 2 weeks", lane: "now", threshold: { value: 20, unit: "%", label: "A page loses 20% of its clicks for 2 weeks" }, preview: { count: 4 }, score: { acted: 3, dismissed: 0 } }),
  w({ kind: "search.nearPage1", agent: "search", title: "A keyword is close to page 1", lane: "digest", threshold: { value: 1000, unit: "impressions a week", label: "Position 8\u201315 with 1,000 impressions a week" }, preview: { count: 12 }, score: { acted: 2, dismissed: 2 } }),
  w({ kind: "search.indexProblem", agent: "search", title: "Google reports a new indexing problem", lane: "now", preview: { count: 2 }, score: { acted: 1, dismissed: 0 } }),
  w({ kind: "search.lowCtr", agent: "search", title: "A page gets few clicks for its rank", lane: "digest", demoted: true, preview: { count: 18 }, score: { acted: 0, dismissed: 3 } }),
  w({ kind: "outbound.replyWaiting", agent: "outbound", title: "A reply is waiting", lane: "now", preview: { count: 22 }, score: { acted: 14, dismissed: 1 } }),
  w({ kind: "outbound.buyerQuiet", agent: "outbound", title: "A buyer hasn't replied in 4 days", lane: "now", threshold: { value: 4, unit: "days", label: "A buyer hasn't replied in 4 days" }, preview: { count: 7 }, score: { acted: 2, dismissed: 1 } }),
  w({ kind: "abm.pricingVisits", agent: "abm", title: "A target account visits your pricing page", lane: "now", preview: { count: 11 }, score: { acted: 7, dismissed: 1 } }),
  w({ kind: "abm.dealQuiet", agent: "abm", title: "A deal has no email or call for 7 days", lane: "now", threshold: { value: 7, unit: "days", label: "A deal has no email or call for 7 days" }, preview: { count: 6 }, score: { acted: 3, dismissed: 0 } }),
  w({ kind: "abm.renewalRisk", agent: "abm", title: "A renewal is near and nobody has been in touch", lane: "now", threshold: { value: 30, unit: "days", label: "Renewal within 30 days and no activity for 10 days" }, preview: { count: 1 }, paused: "Paused: the HubSpot sign-in expired on Dec 21" }),
  w({ kind: "newsletter.openDrop", agent: "newsletter", title: "Opens or clicks drop 20% on a send", lane: "now", threshold: { value: 20, unit: "%", label: "Opens or clicks drop 20% on a send of 200 or more" }, preview: { count: 3 }, score: { acted: 1, dismissed: 0 } }),
  w({ kind: "newsletter.unsubSpike", agent: "newsletter", title: "5 or more unsubscribes on one send", lane: "now", threshold: { value: 5, unit: "unsubscribes", label: "5 or more unsubscribes, twice the usual" }, preview: { count: 2 } }),
  w({ kind: "linkedin.hotPost", agent: "linkedin", title: "A post does better than usual", lane: "now", preview: { count: 8 }, score: { acted: 5, dismissed: 2 } }),
  w({ kind: "ads.cplUp", agent: "ads", title: "Cost per lead up 25% over 7 days", lane: "digest", threshold: { value: 25, unit: "%", label: "Cost per lead up 25% over 7 days on $50 or more" }, preview: { count: 5 }, score: { acted: 1, dismissed: 1 } }),
];
const BASE: Record<string, number> = Object.fromEntries(watchers.map((x) => [x.kind, x.preview?.count ?? 0]));
const START: Record<string, number> = Object.fromEntries(watchers.filter((x) => x.threshold).map((x) => [x.kind, x.threshold!.value]));
/** A higher bar speaks less: the 90-day count scales with the default threshold over the new one. */
const countAt = (kind: string, v?: number) => { const b = BASE[kind] ?? 0, s = START[kind]; return !s || !v ? b : Math.max(0, Math.round((b * s) / v)); };
const relabel = (x: Watcher, v: number): Watcher => {
  if (!x.threshold) return x;
  const old = String(x.threshold.value), nu = String(v);
  const swap = (s: string) => s.replace(new RegExp(`\\b${old.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?=\\D|$)`), nu);
  return { ...x, title: swap(x.title), threshold: { ...x.threshold, value: v, label: swap(x.threshold.label) }, preview: { count: countAt(x.kind, v) } };
};
const setWatcher = (kind: string, p: { on?: boolean; lane?: WatchLane; threshold?: number }) => {
  watchers = watchers.map((x) => {
    if (x.kind !== kind) return x;
    let n = { ...x };
    if (p.lane) n = { ...n, lane: p.lane, on: p.lane !== "off", demoted: p.lane === "now" ? false : n.demoted };
    if (p.on !== undefined) n = { ...n, on: p.on, lane: p.on ? (n.lane === "off" ? "digest" : n.lane) : "off" };
    if (typeof p.threshold === "number" && p.threshold > 0) n = relabel(n, p.threshold);
    return n;
  });
  changed(["view", "chief.watchers"]);
};

const SAMPLE_LINES: Record<string, string[]> = {
  "search.pageClicks": ["/pricing lost 38% of its clicks (412 \u2192 255)", "/blog/redlining-guide lost 24% of its clicks (180 \u2192 137)", "/integrations/salesforce lost 31% of its clicks (96 \u2192 66)", "/blog/clause-library lost 22% of its clicks (310 \u2192 242)"],
  "outbound.buyerQuiet": ["Dana Ruiz at Brightline Health, no reply in 6 days", "Sam Ortiz at Northwind Legal, no reply in 5 days"],
  "abm.dealQuiet": ["Brightline Health, no email or call for 16 days", "Harbor Freight Legal, no email or call for 9 days"],
};
function preview(kind: string, threshold?: number) {
  const count = countAt(kind, threshold ?? watchers.find((x) => x.kind === kind)?.threshold?.value);
  const lines = SAMPLE_LINES[kind] ?? [watchers.find((x) => x.kind === kind)?.title ?? kind];
  const samples = Array.from({ length: Math.min(3, count) }, (_, i) => ({ at: ago((i * 23 + 4) * 24 * 60), line: lines[i % lines.length]! }));
  return { count, samples };
}

const ACTIVITY = [
  { at: ago(6), line: "Checked Search Console, HubSpot, your site and the newsletter. Nothing unusual." },
  { at: ago(18), line: "HubSpot sync finished. Waited 10 minutes for the rest, then checked deals and contacts." },
  { at: ago(30), line: "Search Console: /pricing down a second week. Told you in Search." },
  { at: ago(48), line: "Brightline Health on the pricing page twice. Told you in ABM and sent a notification." },
  { at: ago(140), line: "Checked LinkedIn Ads. Cost per lead up 27%, saved for the morning digest." },
  { at: ago(400), line: "Search Console re-synced 90 days. Skipped: a re-sync isn't a change." },
];

const STATS: SuggestStat[] = [
  { kind: "outbound.replyWaiting", shown: 22, acted: 14, dismissed: 1, ignored: 5, expired: 2, actedShare: 0.64 },
  { kind: "abm.pricingVisits", shown: 11, acted: 7, dismissed: 1, ignored: 2, expired: 1, actedShare: 0.64 },
  { kind: "linkedin.hotPost", shown: 8, acted: 5, dismissed: 2, ignored: 1, expired: 0, actedShare: 0.63 },
  { kind: "chief.together", shown: 9, acted: 4, dismissed: 1, ignored: 3, expired: 1, actedShare: 0.44 },
  { kind: "search.pageClicks", shown: 4, acted: 3, dismissed: 0, ignored: 1, expired: 0, actedShare: 0.75 },
  { kind: "search.nearPage1", shown: 12, acted: 2, dismissed: 2, ignored: 6, expired: 2, actedShare: 0.17 },
  { kind: "search.lowCtr", shown: 5, acted: 0, dismissed: 3, ignored: 2, expired: 0, actedShare: 0 },
];

const TOPICS: [RegExp, string[]][] = [
  [/rank|keyword|seo|search/, ["search.nearPage1", "search.pageClicks", "search.lowCtr"]],
  [/repl|outbound|buyer/, ["outbound.replyWaiting", "outbound.buyerQuiet"]],
  [/deal|account|abm|pricing|renewal/, ["abm.pricingVisits", "abm.dealQuiet", "abm.renewalRisk"]],
  [/newsletter|unsub|open/, ["newsletter.openDrop", "newsletter.unsubSpike"]],
  [/linkedin|post/, ["linkedin.hotPost"]],
  [/ad|cost per lead|cpl/, ["ads.cplUp"]],
];
const LANE_WORD: Record<WatchLane, string> = { now: "Tell me now", digest: "In the digest", off: "Off" };
function steer(text: string) {
  const s = text.toLowerCase();
  if (/no notifications|stop notif/.test(s)) {
    const hit = watchers.filter((x) => x.lane === "now");
    for (const x of hit) setWatcher(x.kind, { lane: "digest" });
    return { ok: true as const, said: "No more desktop notifications. Everything goes in the digest; you can move single watchers back in What I watch.", changed: hit.map((x) => ({ kind: x.kind, what: `${x.title}: ${LANE_WORD.now} \u2192 ${LANE_WORD.digest}` })) };
  }
  const kinds = TOPICS.find(([re]) => re.test(s))?.[1] ?? [];
  if (!kinds.length) return { ok: true as const, said: "I couldn't match that to something I watch. Try \u201ctell me less about rankings\u201d, or open What I watch.", changed: [] };
  const less = /less|stop|only|fewer/.test(s), off = /stop telling/.test(s);
  const to: WatchLane = off ? "off" : less ? "digest" : "now";
  const hit = watchers.filter((x) => kinds.includes(x.kind) && x.lane !== to);
  for (const x of hit) setWatcher(x.kind, { lane: to });
  if (!hit.length) return { ok: true as const, said: "That's already how it's set.", changed: [] };
  return { ok: true as const, said: to === "off" ? "Done. I'll stop telling you about those." : to === "digest" ? "Done. Those go in the morning digest now, not a message." : "Done. I'll tell you about those as they happen.", changed: hit.map((x) => ({ kind: x.kind, what: `${x.title}: ${LANE_WORD[x.lane]} \u2192 ${LANE_WORD[to]}` })) };
}

registerDemo({
  views: {
    "chief.inbox": () => inbox(),
    "chief.watchers": (p) => { const list = p.agent ? watchers.filter((x) => x.agent === (p.agent as AgentKey)) : watchers; return page({ total: list.length }, list); },
    "chief.activity": () => page({ total: ACTIVITY.length }, ACTIVITY),
    "chief.suggestStats": () => page({ kinds: STATS }),
  },
  actions: {
    "chief.inboxSeen": ({ ids, notified }) => {
      const seen = new Set([...ids, ...(notified ?? [])]);
      rows = rows.map((r) => (seen.has(r.id) ? { ...r, delivered: ids.includes(r.id) ? true : r.delivered, notify: notified?.includes(r.id) ? false : r.notify } : r));
      if (ids.some((id) => AWAY.ids.includes(id))) awayShown = true;
      changed(["view", "chief.inbox"]);
      return { ok: true };
    },
    "chief.suggestionAnswer": ({ id, answer }) => {
      rows = rows.filter((r) => r.id !== id);
      changed(["view", "chief.inbox"]);
      return { ok: true, ...SAID[answer]() };
    },
    "chief.watcherSet": ({ kind, on, lane, threshold }) => { setWatcher(kind, { on, lane, threshold }); return { ok: true }; },
    "chief.watcherPreview": ({ kind, threshold }) => preview(kind, threshold),
    "chief.steer": ({ text }) => steer(text),
  },
});
