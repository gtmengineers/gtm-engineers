// @demo-data — the frame's demo "server" (shared frame, Chief of staff, the workspace): answers contracts/frame.ts from
// the Fernway fixtures and every agent's own Work/flows (components/agent-frame/sources.ts), and owns the demo stores
// (added agents kept in this browser, team chats kept for this tab). Counts, labels and lines are worked out here.
import { AGENTS } from "@/components/agent-frame/registry";
import { BOARD, BRAND, BUDGETS, BY_WEEK, COMPANY, CONNECTIONS, FACTS, FRAME_WORK, HEADLINE, HEADLINE_NO_CRM, ICPS, ME, MEMBERS, RUNS, SCHEDULES, SHIPPED, SPEND, STYLES, WINS, AGENT_CARDS } from "@/components/agent-frame/fixtures";
import { addCustomAgent, customAgents, removeCustomAgent, SKILLS, subscribeCustomAgents, updateCustomAgent } from "@/components/agent-frame/custom-agents";
import { agentAnswer, allChats, createChat, markRead, patchChat, PEOPLE, subscribeChats } from "@/components/agent-frame/team-chats";
import { agentFlows, agentRow, agentWork } from "@/components/agent-frame/sources";
import { CHIEF_PROFILE, customProfile } from "@/components/agent-frame/profiles";
import { addSchedules, allSchedules, type ScheduleEntry } from "@/components/agent-ui/kit/patterns/registry";
import { scheduleFrom, scheduleKey } from "@/components/agent-ui/kit/patterns/schedule";
import type { ProfileSpec } from "@/components/agent-ui/kit";
import { OUTBOUND_PROFILE } from "@/components/agent-outbound/profile-data";
import { ABM_PROFILE } from "@/components/agent-abm/profile-data";
import { SEARCH_PROFILE } from "@/components/agent-search/profile-data";
import { MEDIA_PROFILES } from "./media-profiles";
import type { TCol } from "@/components/agent-ui/kit/table/types";
import type { TRow } from "@/components/agent-ui/kit/table/types";
import type { RecipeStep } from "@/components/agent-ui/kit";
import type { TablePage } from "@/contracts/shape";
import type { AgentKey, AgentStatus, ChiefDashboardView, DemoCompetitor, FlowDef, Product, Schedule, ToolKey, WeekRow, WorkRow } from "@/contracts/frame";
import { changed, liveCounts, page, registerDemo } from "./registry";
import { checkPicked, pickPlays, type Picked } from "@/lib/any-goal";
import { greetingLine } from "@/components/agent-ui/kit/greeting";
import { ACCOUNTS as ABM_ACCOUNTS, PEOPLE as ABM_PEOPLE } from "@/components/agent-abm/data";
import { COMPETITORS as SEARCH_COMPETITORS } from "@/components/agent-search/scenes/fixtures";
import type { KnownChange, LibraryIndexRow, MemoryNote, Suggestion, SuggestionPrefsMore } from "@/contracts/frame";
import "./frame-inbox";
import { CATALOGUE, editSteps, EXAMPLES, readPlaybook, stepOf, type AgentTrigger, type Playbook, type PlaybookTest, type PlaybookTrigger } from "@/lib/playbooks";
import { coverCheck, GOAL_EXAMPLES, makePlan, readGoal, goalReached, reviewGoal, testProgress, type Goal } from "@/lib/goals";
import { withEmailAnswers, finderGroup, finderSummary, launchLinks, pickWithin, readPrice, readyToday, sampleLaunches, samplePeople, sampleReplies, todayOf, DM_RAMP, type Booster, type Launch, type Outreach } from "@/lib/influencers";
import { DEMO_ADS, RENEWAL_DECK } from "@/app/agent/linkedin/_shared/samples";

let work: WorkRow[] | null = null;
/* Playbooks on the demo: the same reader as the server; a test gives the counts the server's recorded
   answers give for the example page. */
const demoTest = (pb: Playbook): PlaybookTest => {
  const has = (id: string) => pb.steps.some((s) => s.step === id && s.can !== "no");
  const N: Record<string, [number, string?]> = { "src.engagers": [10, "4 commented · 6 liked"], "src.visitors": [10, "6 companies visited · their known people"], "find.company": [10, "8 companies"], "split.internal": [8, "2 internal (kept apart) · 8 external"],
    "judge.icp": [4, "tier 1: 2 · tier 2: 1 · tier 3: 1"], "find.email": [3, "1 not found"], "todo.connect": [4], "todo.email": [3], "abm.add": [3, "Buying groups found at the next team review"], "ads.air": [3, "Drafted at the next team review, launched on Approve"], "tell.team": [1] };
  const counts: PlaybookTest["counts"] = CATALOGUE.filter((c) => has(c.id) && N[c.id]).map((c) => ({ key: c.id as string, label: c.label, n: N[c.id]![0], ...(N[c.id]![1] ? { line: N[c.id]![1] } : {}) }));
  const no = pb.steps.filter((s) => s.can === "no");
  if (no.length) counts.push({ key: "skipped", label: "Not possible, skipped", n: no.length, line: no.map((s) => s.why).join(" · ") });
  return { at: "2026-12-10T09:00:00.000Z", counts, sample: [
    { name: "Dana Whitfield", title: "General Counsel", company: "Harbor Point Health", kept: "Tier 1 · Hospital legal teams" }, { name: "Omar Haddad", title: "Account Executive", company: "Acme Legal", kept: "Internal" },
    { name: "Ana Brooks", title: "Chief Financial Officer", company: "Lakeside Hospital Group", kept: "Tier 1 · Hospital legal teams" }, { name: "Ben Clarke", title: "Student", company: "Freelance", kept: "No company" },
    { name: "Ravi Iyer", title: "VP Procurement", company: "Summit Ridge Bank", kept: "Tier 2 · Bank procurement" }, { name: "Zoe Sato", title: "Marketing Manager", company: "Copperline Logistics", kept: "Not a fit" }] };
};
const demoPlaybook = (id: string, text: string, state: Playbook["state"], tested = false, picked?: Picked): Playbook => {
  const r = readPlaybook(text, undefined, new Date(), picked ? checkPicked(text, picked) : undefined);
  if (r.goal?.kind === "custom") r.goal.check = coverCheck(r.goal, r.steps.filter((x) => x.step !== "g.review.custom").map((x) => ({ name: x.step ? stepOf(x.step)?.label ?? x.says : x.says, can: x.can, agent: x.agent ?? undefined, why: x.why })));
  const pb: Playbook = { id, name: r.name, prompt: text, steps: r.steps, state, ...(r.url ? { url: r.url } : {}), createdAt: "2026-12-10T09:00:00.000Z", ...(r.goal ? { goal: r.goal } : {}), activity: [] };
  return tested ? { ...pb, tested: demoTest(pb), lastRun: "Dec 10 · 38 people · 9 ICP fits · 9 connect to-dos · 6 accounts",
    activity: [{ at: "2026-12-10T08:00:00.000Z", what: "Run: 38 people · 9 ICP fits · 9 connect to-dos · 6 accounts", state: "done" }, { at: "2026-12-09T08:00:00.000Z", what: "Run: 41 people · 7 ICP fits · 7 connect to-dos · 5 accounts", state: "done" }, { at: "2026-12-08T16:20:00.000Z", what: "Test on 10 people: 4 ICP fits", state: "done" }] } : pb;
};
/* Goal playbooks on the demo: the same plan and daily review as the server, on recorded numbers. */
const DEMO_CTX = { company: "Fernway", offer: "contract management", buyers: "Legal ops leads and general counsels", test: true };
const planned = (pb: Playbook): Goal => ({ ...pb.goal!, plan: makePlan(pb.goal!, { ...DEMO_CTX, now: new Date(), steps: pb.steps.filter((x) => x.step && x.can !== "no").map((x) => x.step!) }) });
const reviewed = (pb: Playbook, goal: Goal, daysAgo = 0): Playbook => {
  const day = new Date().toISOString().slice(0, 10);
  const start = new Date(Date.now() - daysAgo * 86400000).toISOString().slice(0, 10);
  const g: Goal = { ...goal, plan: { ...goal.plan!, state: "approved", approvedAt: `${start}T09:00:00.000Z` }, source: "test" };
  g.progress = testProgress(g, pb.id, start, day);
  g.review = reviewGoal(g, pb.id, day);
  const act = (d: number, what: string) => ({ at: new Date(Date.now() - d * 86400000).toISOString(), what, state: "done" as const });
  return { ...pb, state: "on", goal: g, lastRun: `${day.slice(5)} · ${g.review.line}`, activity: [act(0, `Daily review: ${g.review.line}`), ...(daysAgo ? [act(1, "Daily review"), act(daysAgo, "Plan approved"), act(daysAgo, "Made the plan · test research")] : [act(0, "Plan approved"), act(0, "Made the plan · test research")])] };
};
const example = (start: string) => GOAL_EXAMPLES.find((e) => e.name.startsWith(start))!.text;
const demoGoal = demoPlaybook("pb-goal", `${example("Grow")}\nStarting point: 9000`, "draft");
// The influencer finder on the demo: 20 launches picked, everyone who boosted them read, 3 days of 50 asks, replies in.
const demoLaunch = demoPlaybook("pb-launch", `${example("Find influencers")}\nTarget date: in 1 month`, "draft");
const finders = new Map<string, { launches: Launch[]; people: Booster[]; o: Outreach }>();
{
  // Three days in: 62 emailed on day 1 from 5 Instantly inboxes, DMs on the ramp (8, 12, 18), replies coming in.
  const launches = sampleLaunches(DEMO_CTX.offer);
  let people = samplePeople(launches, "demo");
  for (let d = 3; d >= 1; d--) {
    const day = new Date(Date.now() - d * 86400000).toISOString().slice(0, 10);
    const r = readyToday(people, day);
    const mail = new Set(d === 3 ? r.email.slice(0, 62).map((x) => x.key) : []);
    const dm = new Set(r.add.slice(0, DM_RAMP[3 - d]).map((x) => x.key));
    people = sampleReplies(people, `demo:${d}`).map((x) => (mail.has(x.key) ? { ...x, state: "asked" as const, askedOn: day, emailedOn: day }
      : dm.has(x.key) ? { ...x, state: "asked" as const, askedOn: x.askedOn ?? day, dmDue: day, dmSentOn: day } : x));
  }
  const today = new Date().toISOString().slice(0, 10);
  // Some answered the email (kept off the DM list), one bounced (on it).
  const em = people.filter((x) => x.emailedOn && x.state === "asked");
  people = withEmailAnswers(people, [...em.slice(0, 9).map((x) => ({ email: x.email!, kind: "replied" as const })), ...em.slice(9, 10).map((x) => ({ email: x.email!, kind: "bounced" as const }))]).people;
  const due = new Set(readyToday(people, today).add.map((x) => x.key));
  people = people.map((x) => (due.has(x.key) ? { ...x, dmDue: today } : x));
  finders.set("pb-launch", { launches, people, o: { sender: "Instantly", campaignId: "demo-asks", inboxes: 5, perDay: 60 } });
}
const launchReviewed = (() => { const pb = reviewed(demoLaunch, planned(demoLaunch), 3); const f = finders.get("pb-launch")!; const asked = f.people.filter((x) => x.state !== "new").length;
  const g: Goal = { ...pb.goal!, progress: [{ day: new Date().toISOString().slice(0, 10), value: asked }] }; g.review = reviewGoal(g, pb.id, new Date().toISOString().slice(0, 10), { prices: f.people.filter((x) => x.price).length }); return { ...pb, goal: g, lastRun: `${g.review.day.slice(5)} · ${g.review.line}` }; })();
let playbooks: Playbook[] = [reviewed(demoGoal, planned(demoGoal), 12), launchReviewed, demoPlaybook("pb-demo", EXAMPLES[0]!.text, "on", true)];
// Agents' triggers (step 6): "when something happens, ask an agent". One to start the demo.
let agentTriggers: AgentTrigger[] = [{ id: "trg_demo1", name: "Big deal won", kind: "ask", agent: "abm", say: "Find three look-alike accounts and add them to ABM as targets",
  when: { event: "crm.deal.won", minAmount: 20000, dailyCap: 20, budgetId: null, enabled: true, last: "Northwind Health won ($24,000, HubSpot)" } }];
const DEMO_STAGES = ["Discovery", "Demo booked", "Proposal sent", "Negotiation", "Closed won", "Closed lost"];
const DEMO_BUDGETS = [{ id: "demo-abm", name: "ABM" }, { id: "demo-content", name: "Content" }];
/** An @agent's answer in a team chat: it "thinks" for a moment, then its answer replaces the placeholder (a job on the
 *  data side, not a screen timer). */
function answerInChat(chatId: string, msgId: string, agent: string, ask: string, thread?: string, afterMs = 1200) {
  setTimeout(() => {
    const swap = <M extends { id: string; thinking?: boolean; text?: string }>(m: M): M => (m.id === msgId ? { ...m, thinking: false, text: agentAnswer(agent, ask) } : m);
    patchChat(chatId, (cc) => ({ ...cc, msgs: cc.msgs.map((m) => (thread && m.id === thread ? { ...m, replies: m.replies?.map(swap) } : swap(m))) }));
  }, afterMs);
}
const touched = () => note(["view", "chief.playbooks"], ["view", "chief.triggers"]);
/** The trigger an action names: a playbook's (by its id, or { trigger: "pb:…" }) or an agent's ({ trigger: "trg_…" }). */
function demoTrigger(b: { id?: string; trigger?: string }) {
  if (b.trigger?.startsWith("trg_")) { const t = agentTriggers.find((x) => x.id === b.trigger); if (!t) throw new Error("That trigger is gone");
    return { name: t.name, when: t.when as PlaybookTrigger | undefined, did: `${AGENTS.find((a) => a.key === t.agent)?.name ?? t.agent} would answer “${t.say}” about it and put the answer on Work`, ask: true,
      set: (w?: PlaybookTrigger) => { agentTriggers = w ? agentTriggers.map((x) => (x.id === t.id ? { ...x, when: w } : x)) : agentTriggers.filter((x) => x.id !== t.id); } };
  }
  const id = b.trigger ? b.trigger.replace(/^pb:/, "") : b.id; const p = playbooks.find((x) => x.id === id);
  return { name: p?.name ?? "the playbook", when: p?.when, did: `Run “${p?.name ?? "the playbook"}”`, ask: false,
    set: (w?: PlaybookTrigger) => { playbooks = playbooks.map((x) => { if (x.id !== id) return x; const { when: _w, ...rest } = x; return w ? { ...rest, when: w } : rest; }); } };
}
/** A trigger's "when" from a form's fields (the same rules as the server's). */
function demoWhen(prev: PlaybookTrigger | undefined, key: string, b: { event: PlaybookTrigger["event"]; stages?: string[]; minAmount?: number; field?: string; contains?: string; intents?: string[]; url?: string; paid?: boolean; dailyCap?: number; budgetId?: string | null; enabled: boolean }): PlaybookTrigger {
  const { event, stages, minAmount, field, contains, intents, url, paid } = b;
  return { event, ...(event === "page.changed" ? { ...(url ? { url } : {}), ...(paid ? { paid: true } : {}), ...(contains ? { contains } : {}), page: url && url === prev?.url ? prev?.page ?? {} : {} } : event === "webhook" || event === "reply" ? { url: prev?.event === "webhook" || prev?.event === "reply" ? prev.url : `https://app.example.com/api/hooks/th_demo${key.replace(/[^a-z0-9]/gi, "")}`, ...(event === "reply" ? (intents?.length ? { intents } : {}) : contains ? { contains, ...(field ? { field } : {}) } : {}) } : { ...(stages?.length ? { stages } : {}), ...(minAmount ? { minAmount } : {}) }), dailyCap: b.dailyCap ?? 20, budgetId: b.budgetId ?? null, enabled: b.enabled, ...(prev?.last ? { last: prev.last } : {}) };
}
const triggerList = (): AgentTrigger[] => [...playbooks.filter((p) => p.when).map((p): AgentTrigger => ({ id: `pb:${p.id}`, name: p.name, kind: "playbook", playbook: { id: p.id, name: p.name, state: p.state }, when: p.when! })), ...agentTriggers];
// The demo keeps playbooks and influencer lists in this browser for the day, so a reload doesn't lose what you did
//. The real app saves on the server.
const SAVED = `demo-playbooks-${new Date().toISOString().slice(0, 10)}`;
try {
  const j = typeof window !== "undefined" ? window.localStorage.getItem(SAVED) : null;
  if (j) { const v = JSON.parse(j) as { playbooks: Playbook[]; agentTriggers?: AgentTrigger[]; finders: [string, { launches: Launch[]; people: Booster[]; o: Outreach }][] }; playbooks = v.playbooks; if (v.agentTriggers) agentTriggers = v.agentTriggers; for (const [k, f] of v.finders) finders.set(k, f); }
} catch { /* a broken save: start fresh */ }
function persist() { try { if (typeof window !== "undefined") window.localStorage.setItem(SAVED, JSON.stringify({ playbooks, agentTriggers, finders: [...finders] })); } catch { /* full: skip */ } }
/** Every change tells the screens, and saves playbooks and lists for the next load. */
/** Suggestions from Chief of staff and the agents (menu bar panel, Chief's For today): the demo's day, kept in this tab. */
const SUGGEST_AT = new Date(Date.now() - 4 * 60_000).toISOString();
const sug = (s: Omit<Suggestion, "status" | "created_at" | "kind"> & { kind?: string }): Suggestion => ({ kind: "note", status: "open", created_at: SUGGEST_AT, ...s });
let suggestions: Suggestion[] = [
  sug({ id: "s-chief", agent: "chief", kind: "hot-account", when: "across your agents", title: "Brightline Health is your hottest account this week. Three agents saw it.", why: "ABM saw 3 pricing visits, Outbound has a reply from Dana, LinkedIn saw 4 of their people comment. I lined up one plan: answer Dana today, email the rest Thursday.", action: { label: "See the plan", open: { agent: "chief", panel: "work" } }, done: "Plan added to Work" }),
  sug({ id: "s-abm", agent: "abm", kind: "site-visits", when: "from site visits", title: "Brightline Health looked at your pricing page 3 times this week.", why: "They moved to Engaged on Dec 18. Your last touch was 12 days ago. I drafted a short email to Dana Ruiz, their head of legal ops.", action: { label: "Review the email", open: { agent: "abm", panel: "work" } }, done: "Email opened" }),
  sug({ id: "s-out", agent: "outbound", kind: "replies", when: "from your inbox", title: "2 replies are waiting since yesterday.", why: "Both said yes to a call. I drafted answers with your booking link.", action: { label: "Send both answers", run: { action: "outbound.sendReplies" } }, urgent: true, done: "2 answers sent" }),
  sug({ id: "s-seo", agent: "search", kind: "rank-drop", when: "from rank checks", title: "\u201cclause library software\u201d slipped from #4 to #9.", why: "Rank check Monday vs today. The page above you now answers pricing; yours doesn\u2019t. I wrote a refresh plan for your page.", action: { label: "Open the refresh plan", open: { agent: "search", panel: "work" } }, done: "Plan added to Work" }),
  sug({ id: "s-li", agent: "linkedin", kind: "post-spike", when: "from your posts", title: "Your Tuesday post got 3\u00d7 your usual comments.", why: "41 comments vs 13 on a usual post; 6 from target accounts. I drafted a follow-up post for Thursday.", action: { label: "Review the post", open: { agent: "linkedin", panel: "work" } }, done: "Post opened" }),
  sug({ id: "s-pay", agent: "abm", kind: "find-emails", when: "needs a yes", title: "12 people at Brightline Health have no email yet.", why: "Finding emails is a paid lookup, so I only ask. Nothing runs without your yes.", action: { label: "Find 12 emails" }, paid: { cents: 36, label: "$0.36" }, done: "Finding 12 emails · $0.36" }),
];
const setSuggestion = (id: string, status: Suggestion["status"]) => { suggestions = suggestions.map((x) => (x.id === id ? { ...x, status } : x)); changed(["view", "chief.suggestions"]); };
const SUGGEST_KINDS = ["search.rankDrop", "search.nearPage1", "outbound.replyWaiting", "outbound.underPlan", "outbound.mailboxCap", "abm.pricingVisits", "abm.stageUp", "abm.noTouch", "abm.findEmails", "abm.emailSetup", "linkedin.hotPost", "linkedin.nothingScheduled", "pr.competitorChanges", "ads.competitorAds", "chief.together"];
let suggestPrefs = { muted: [] as string[], quietFrom: null as number | null, quietTo: null as number | null, briefAt: "08:30",
  weekendsOff: true, urgentBreaksThrough: false, pausedUntil: null as string | null, knownChanges: [{ from: "2026-12-24", to: "2027-01-02", label: "Holiday" }] as KnownChange[], writer: "auto" as SuggestionPrefsMore["writer"] };
function suggestionPrefsPage() {
  const { muted, ...rest } = suggestPrefs;
  return page({ ...rest, kinds: SUGGEST_KINDS.map((kind) => ({ kind, agent: kind.split(".")[0] as Suggestion["agent"], muted: muted.includes(kind) })) });
}
const setPrefs = (p: Partial<typeof suggestPrefs>) => { suggestPrefs = { ...suggestPrefs, ...p }; changed(["view", "chief.suggestionPrefs"]); };
function suggestionsPage() { return page({ open_count: suggestions.filter((x) => x.status === "open").length, checked_at: SUGGEST_AT }, suggestions); }

// Company › Memory: what the agents keep from chats (this tab only).
let memory: MemoryNote[] = [
  { id: "m1", text: "Fernway sells to legal ops leads at mid-size US companies", kind: "fact", source: { agent: "chief", chatId: "demo", mine: true, at: "2026-12-22T15:00:00Z", label: "From your chat with Chief · Dec 22" }, updatedAt: "2026-12-22T15:00:00Z" },
  { id: "m2", text: "Keep emails under 90 words", kind: "preference", personal: true, source: { agent: "outbound", chatId: "demo", mine: true, at: "2026-12-23T10:00:00Z", label: "From your chat with Outbound · Dec 23" }, updatedAt: "2026-12-23T10:00:00Z" },
];
function note(...keys: Parameters<typeof changed>) { changed(...keys); if (keys.some((k) => String(k[1]).startsWith("chief."))) persist(); }
const demoSetup = new Map<string, unknown>();
/** Every agent's Work: one source for every needs-you count, the Needs you card and Chief's Work. */
const allWork = () => (work ??= [...FRAME_WORK, ...agentWork()]);

const URGENT: Record<string, number> = { stopped: 0, money: 1, reply: 2 };
/** An agent row's one plain line: its most urgent needs-you item, else what it waits on, else its last line. */
function rowLine(k: AgentKey, d: Partial<AgentStatus>): string {
  const first = allWork().filter((w) => w.agent === k && w.group === "needs").sort((x, y) => (x.urgent ? URGENT[x.urgent]! : 9) - (y.urgent ? URGENT[y.urgent]! : 9))[0];
  if (first) return first.title;
  return d.waiting ?? d.last ?? allWork().find((w) => w.agent === k && w.group === "done")?.title ?? "Up to date";
}
function agentStatus(): AgentStatus[] {
  return AGENTS.map((a) => {
    const d = a.key === "chief" ? {} : agentRow(a.key);
    if (d.off) return { key: a.key, ...d, own: d };
    return { key: a.key, ...d, own: d, needs: allWork().filter((w) => w.agent === a.key && w.group === "needs").length, running: d.running ?? allWork().filter((w) => w.agent === a.key && w.group === "running").length, line: rowLine(a.key, d) };
  });
}
const allFlowDefs = (): FlowDef[] => AGENTS.flatMap((a) => (a.key === "chief" ? a.chiefFlows ?? [] : agentFlows(a.key)));

let schedules: Schedule[] = SCHEDULES;

/* Every schedule in the workspace in the editor's shape: what each agent registered, the scheduled jobs, and the
   schedules each agent's profile lists (one entry per name; later ones fill in). */
function allScheduleEntries(): ScheduleEntry[] {
  const out = new Map<string, ScheduleEntry>();
  const add = (list: ScheduleEntry[]) => { for (const x of list) out.set(x.id, { ...out.get(x.id), ...x }); };
  add(allSchedules());
  add(schedules.map((x) => ({ id: scheduleKey(x.what), name: x.what, price: x.price?.split(" ·")[0], value: scheduleFrom(x.when, x.state === "off"), agent: AGENTS.find((a) => a.key === x.agent)?.name, readOnly: x.state === "locked", note: x.note })));
  const profiles: [string, ProfileSpec][] = [["Chief of staff", CHIEF_PROFILE], ["Outbound", OUTBOUND_PROFILE], ["ABM", ABM_PROFILE], ["Search & AI answers", SEARCH_PROFILE],
    ...Object.entries(MEDIA_PROFILES).map(([k, v]): [string, ProfileSpec] => [AGENTS.find((a) => a.key === k)?.name ?? k, v])];
  for (const [agent, spec] of profiles) add(spec.schedules.map((x) => ({ id: scheduleKey(x.what), name: x.what, price: x.price, value: scheduleFrom(x.when, x.paused), agent })));
  return [...out.values()];
}

/* Small tables the frame serves (Library item, two tools). */
const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, num = false): TCol => ({ id, label, kind, width, num });
function tablePage(name: string, noun: [string, string], columns: TCol[], rows: Record<string, string | number>[]): TablePage {
  return page({ name, noun, total: rows.length, columns }, rows.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) })));
}

/** The competitors Search watches (demo): each opens its own page (pattern 4) from Library › Competitors. */
export const COMPETITORS: DemoCompetitor[] = [
  { slug: "ironclad", name: "Ironclad", domain: "ironclad.com", shared: 142, beats: 61, ai: "7 of 12" },
  { slug: "juro", name: "Juro", domain: "juro.com", shared: 96, beats: 34, ai: "4 of 12" },
  { slug: "spotdraft", name: "SpotDraft", domain: "spotdraft.com", shared: 71, beats: 22, ai: "3 of 12" },
];
let competitors: DemoCompetitor[] = COMPETITORS;


export const STEPS: RecipeStep[] = [
  { id: "s1", name: "Find", line: "Legal ops leaders at 200–2,000 people", fields: [{ kind: "select", id: "list", label: "From", value: "Legal ops Q1", options: ["Legal ops Q1", "Webinar leads Nov", "Mid-size carriers"] }] },
  { id: "s2", name: "Score", line: "Keep the ones that fit", price: "$0.0005 a row", fields: [{ kind: "select", id: "keep", label: "Keep when", value: "Fit is Keep", options: ["Fit is Keep", "Score is 60 or more"] }] },
  { id: "s3", name: "Write", line: "First line from your AI, two offers", fields: [
    { kind: "split", id: "offer", label: "Offer", a: "15-minute renewal audit", b: "Free clause library template", share: 50 },
    { kind: "spintax", id: "open", label: "Opening line (spintax)", value: "{Hi|Hello} {first name}, {saw|noticed} you're hiring {contract managers|in legal ops}." },
  ] },
  { id: "s4", name: "Send", line: "Instantly · 3 steps over 9 days", fields: [{ kind: "select", id: "cap", label: "Per inbox a day", value: "40", options: ["20", "30", "40", "50"] }] },
];


export const KEYS: ToolKey[] = [
  { tool: "Instantly", key: "inst_••••••••••••3f9a", by: "Jordan Lee", used: "Today 9:12", for: "Outbound sends" },
  { tool: "Apollo", key: "apl_••••••••••••81cc", by: "Sarah Kim", used: "Yesterday", for: "Finding people (your own plan)" },
  { tool: "HubSpot", key: "pat-na1-••••••••••••d204", by: "Sarah Kim", used: "Today 8:40", for: "Contacts, owners and deals" },
  { tool: "Lob", key: "live_••••••••••••a71e", by: "Sarah Kim", used: "Nov 30", for: "ABM direct mail" },
];

export const PRODUCTS: Product[] = [
  { name: "Clause Library", line: "Approved clauses your team reuses in every contract", url: "fernway.io/clause-library", price: "$49 a seat a month" },
  { name: "Renewals", line: "Never miss an auto-renewal: reminders 90, 60 and 30 days out", url: "fernway.io/renewals", price: "$29 a seat a month" },
  { name: "Approvals", line: "Contract approvals in one place, with who signed off when", url: "fernway.io/approvals", price: "Included" },
];


/* Chief's Dashboard: worked out here once (the stat row, the chart, pipeline by agent). */
const AGENT_KEYS = ["search", "abm", "outbound", "linkedin", "ads", "other"] as const;
const weekTotal = (w: WeekRow) => AGENT_KEYS.reduce((n, k) => n + w[k], 0);
const k$ = (n: number) => (n >= 1000 ? `$${(n / 1000).toFixed(2)}M` : `$${n}K`);
/** "+18%" -> 18 %, "+9" -> 9, "+$42K" -> 42 K, "$38 better" -> -38 (lower is better). */
function changeOf(delta: string) {
  const n = Number(/[\d.]+/.exec(delta)?.[0] ?? 0);
  if (/better/.test(delta)) return { change: -n, suffix: "", invert: true };
  return { change: delta.trim().startsWith("-") ? -n : n, suffix: delta.includes("%") ? "%" : delta.includes("K") ? "K" : "" };
}
function dashboard(): ChiefDashboardView {
  const weeks = BY_WEEK;
  const now = weeks.at(-1)!, before = weeks.at(-2)!;
  const nine = weeks.reduce((n, w) => n + weekTotal(w), 0);
  const rows = AGENT_KEYS.map((k): TRow => {
    const all = weeks.reduce((n, w) => n + w[k], 0);
    const d = now[k] - before[k];
    return { id: k, cells: { agent: k === "other" ? "Other" : AGENTS.find((a) => a.key === k)?.name ?? k, now: k$(now[k]), before: k$(before[k]), change: d > 0 ? `+$${d}K` : d < 0 ? `-$${-d}K` : "$0", all: k$(all), share: `${Math.round((all / nine) * 100)}%` } };
  });
  return page({
    stats: HEADLINE.map((h) => ({ label: h.label, value: h.value, ...changeOf(h.delta), spark: h.spark, vs: h.source.replace(/^From /, "") })),
    chart: { value: k$(weekTotal(now)), caption: `All agents · week of ${now.week}`, data: weeks.map((w) => ({ label: w.week, all: weekTotal(w), abm: w.abm, search: w.search })) },
    table: {
      name: "Pipeline by agent", noun: ["agent", "agents"], total: AGENT_KEYS.length,
      columns: [
        { id: "agent", label: "Agent", kind: "text", width: 200 }, { id: "now", label: `Week of ${now.week}`, kind: "number", width: 130, num: true },
        { id: "before", label: `Week of ${before.week}`, kind: "number", width: 130, num: true }, { id: "change", label: "Change", kind: "number", width: 100, num: true },
        { id: "all", label: `${weeks.length} weeks`, kind: "number", width: 110, num: true }, { id: "share", label: "Share", kind: "number", width: 90, num: true },
      ],
    },
  }, rows);
}
subscribeCustomAgents(() => note(["view", "frame.customAgents"]));
subscribeChats(() => note(["view", "frame.teamChats"]));

registerDemo({
  views: {
    "frame.session": () => page({ me: ME, company: { id: "fernway", ...COMPANY }, role: "owner", groups: [{ id: "fernway-group", name: "Fernway", companies: [{ id: "fernway", name: COMPANY.name, role: "owner", current: true }, { id: "fernway-eu", name: "Fernway EU", role: "owner", current: false }] }] }),
    // The demo's Find searches only screen names (the palette's own list); a real company's searches its work.
    "frame.find": (p) => page({ q: String(p?.q ?? ""), total: 0 }, []),
    "frame.work": () => {
      const w = allWork();
      const n = (g: WorkRow["group"]) => w.filter((x) => x.group === g).length;
      const needs = n("needs");
      return page({ needs, running: n("running"), waiting: n("waiting"), scheduled: n("scheduled"), done: n("done"), total: w.length, label: needs ? `Work · ${needs}` : "Work" }, w);
    },
    "frame.agents": () => { const rows = agentStatus(); return page({ total: rows.length }, rows); },
    "frame.flows": () => { const rows = allFlowDefs(); return page({ total: rows.length }, rows); },
    "frame.board": () => page({ total: BOARD.length }, BOARD),
    "chief.finder": (p) => {
      const pb = playbooks.find((x) => x.id === String(p.id ?? "")); const f = finders.get(String(p.id ?? "")) ?? { launches: [], people: [], o: {} };
      const linked = f.people.map((x) => (x.state === "new" && !x.dmDue ? x : { ...x, link: "demo" }));
      const grp = finderGroup(linked, p.state ? String(p.state) : undefined);
      return page({ ...finderSummary(f.launches, f.people, pb?.goal?.budget ?? 0), launchList: f.launches, state: grp.state, counts: grp.counts, today: todayOf(linked, f.o) }, grp.rows);
    },
    "chief.playbooks": () => page({ total: playbooks.length, on: playbooks.filter((p) => p.state === "on").length, steps: CATALOGUE.length, crm: ["HubSpot"], stages: DEMO_STAGES, budgets: DEMO_BUDGETS }, playbooks),
    "chief.triggers": () => { const rows = triggerList(); return page({ total: rows.length, on: rows.filter((t) => t.when.enabled).length, crm: ["HubSpot"], stages: DEMO_STAGES, budgets: DEMO_BUDGETS }, rows); },
    "frame.activity": () => page({ total: RUNS.length, failed: RUNS.filter((r) => r.failed).length, schedules }, RUNS),
    "frame.scheduledJobs": (p) => { const rows = p.agent ? schedules.filter((s) => s.agent === p.agent) : schedules; return page({ total: rows.length, on: rows.filter((s) => s.state === "on").length }, rows); },
    "frame.schedules": (p) => { const all = allScheduleEntries(); const rows = p.agent ? all.filter((s) => s.agent === p.agent) : all; return page({ total: rows.length, on: rows.filter((s) => s.value.on).length }, rows); },
    "frame.connections": () => page({ total: CONNECTIONS.length, on: CONNECTIONS.filter((c) => c.state === "on").length, failing: CONNECTIONS.filter((c) => c.state === "failing").length }, CONNECTIONS),
    "frame.team": () => page({ total: MEMBERS.length, invited: MEMBERS.filter((m) => m.state === "invited").length, budgets: BUDGETS }, MEMBERS),
    "frame.company": () => page({ company: COMPANY, brand: BRAND, styles: STYLES, icps: ICPS, products: PRODUCTS }, FACTS),
    "frame.keys": () => page({ total: KEYS.length }, KEYS),
    "chief.results": () => page({ headline: HEADLINE, headlineNoCrm: HEADLINE_NO_CRM, spend: SPEND, agentCards: AGENT_CARDS, wins: WINS, shipped: SHIPPED }, BY_WEEK),
    "frame.skills": () => page({ total: SKILLS.length }, SKILLS),
    "frame.customAgents": () => { const rows = customAgents(); return page({ total: rows.length }, rows); },
    "chief.dashboard": () => dashboard(),
    "chief.asks": () => page({ total: 0 }, []),
    "chief.memory": () => page({ total: memory.length, history: [] }, memory),
    "chief.chat": (q) => page({ chatId: String(q?.chatId ?? ""), more: false }, []),
    "chief.chats": (q) => page({ total: 0, agent: (q?.agent ?? "chief") as never }, []),
    "chief.drafts": () => page({ total: 0 }, []),
    "chief.plans": () => page({ total: 0 }, []),
    "chief.playbookList": () => page({ total: playbooks.length }, playbooks.map((p) => ({ id: `pb:${p.id}`, name: p.name, state: p.state, href: `/agent/playbooks/${p.id}`, steps: p.steps.length, done: 0, waits: false }))),
    "frame.data": () => page({ tools: 0, failing: 0, live: [], inside: [] }, []),
    "frame.dataRows": () => page({ table: "", name: "", what: "", columns: [], more: false, offset: 0 }, []),
    "chief.posts": () => page({ accounts: [], lessons: [], review: null, platforms: [], enough: 6, igConnected: false, newsletter: false }, []),
    "chief.suggestions": () => suggestionsPage(),
    "chief.suggestionPrefs": () => suggestionPrefsPage(),
    // The demo's review is its sample page (ReviewDoc); this view answers only a real company.
    "chief.weekly": () => page({ week: null, headline: "", text: "", source: "template" as const, numbers: [], moves: [], next: null }),
    "chief.brief": () => {
      const needs = allWork().filter((w) => w.group === "needs");
      const items = needs.slice(0, 4).map((w) => ({ agent: w.agent, line: w.title }));
      return page({ day: "2026-12-08", quiet: needs.length === 0, source: "template" as const, items,
        // The demo's line is the kit's greeting (the screens looked like this before the briefing had data).
        text: greetingLine(ME.first) });
    },
    "frame.competitors": () => page({ total: competitors.length }, competitors),
    "frame.recipe": () => page({ name: "Legal ops Q1 · campaign" }, STEPS),
    "frame.library": () => libraryIndex(),
    // The demo saves set-ups in this tab only (Phase B saves them for the company).
    "frame.siteRead": () => page({ state: "failed" as const, lines: [], error: "The demo doesn't open other sites" }),
    "frame.setup": (p) => { const v = demoSetup.get(`${p.agent}.${p.part}`); return page({ agent: String(p.agent ?? ""), part: String(p.part ?? ""), value: v ?? null, saved: v !== undefined }); },
    "frame.samples": () => page({ deck: RENEWAL_DECK, ads: DEMO_ADS }),
    "frame.profile": (p) => { const c = customAgents().find((a) => a.id === p.agent); return page({ profile: p.agent === "chief" || !c ? CHIEF_PROFILE : customProfile(c) }); },
    // The demo keeps every message of a chat in this tab: nothing older to page in.
    "frame.chatHistory": (p) => page({ chatId: String(p.chatId ?? "") }, []),
    "frame.teamChats": () => { const rows = allChats(); return page({ people: PEOPLE, unread: rows.filter((c) => c.unread).length, mentions: rows.reduce((s, c) => s + (c.mentions ?? 0), 0) }, rows); },
  },
  lists: {
    "frame.launchCreatives": () => tablePage("Launch creatives", ["creative", "creatives"], [col("name", "Creative", "text", 240), col("size", "Size", "text", 110), col("channel", "Channel", "pick", 120), col("state", "State", "pick", 110)],
      [["Clause library · banner A", "1200×628", "LinkedIn", "Approved"], ["Clause library · banner B", "1200×628", "LinkedIn", "Approved"], ["Renewals checklist · square", "1080×1080", "LinkedIn", "In review"], ["Webinar · story", "1080×1920", "Instagram", "Draft"], ["Pricing · search ad", "—", "Google Ads", "Approved"], ["Launch · email header", "600×200", "Newsletter", "Approved"]].map(([name, size, channel, state]) => ({ name, size, channel, state }))),
  },
  actions: {
    "frame.tool.news": (v) => tablePage(`News · ${v.q}`, ["article", "articles"], [col("title", "Headline", "text", 340), col("outlet", "Outlet", "text", 140), col("by", "Journalist", "person", 150)],
      [[`Why legal teams are rethinking ${v.q}`, "Legaltech News", "Anna Brooks"], [`${v.q}: the 2027 buyer's guide`, "TechCrunch", "Ravi Shah"], [`Small firms adopt ${v.q}`, "Law.com", "Mia Torres"]].map(([title, outlet, by]) => ({ title, outlet, by }))),
    "frame.addCustomAgent": (req) => addCustomAgent(req),
    "frame.updateCustomAgent": ({ id, patch }) => { updateCustomAgent(id, patch); return { ok: true }; },
    "frame.removeCustomAgent": ({ id }) => { removeCustomAgent(id); return { ok: true }; },
    "frame.createTeamChat": (req) => createChat(req),
    "frame.postInChat": ({ chatId, thread, msgs }) => {
      patchChat(chatId, (cc) => (thread ? { ...cc, msgs: cc.msgs.map((m) => (m.id === thread ? { ...m, replies: [...(m.replies ?? []), ...msgs] } : m)) } : { ...cc, msgs: [...cc.msgs, ...msgs] }));
      // As the server does: the post itself gets each @agent's answer, staggered like a real reply.
      const said = msgs.find((m) => !m.thinking && m.text)?.text ?? "";
      msgs.filter((m) => m.thinking).forEach((m, i) => answerInChat(chatId, m.id, m.from, said, thread, 900 + i * 500));
      return { ok: true };
    },
    "frame.updateChat": ({ id, patch }) => { patchChat(id, (cc) => ({ ...cc, ...patch })); return { ok: true }; },
    "frame.approveInChat": ({ chatId, msgId, done }) => { patchChat(chatId, (c) => ({ ...c, msgs: c.msgs.map((m) => (m.id === msgId && m.event?.k === "approve" ? { ...m, event: { ...m.event, done } } : m)) })); return { ok: true }; },
    "frame.markChatRead": ({ id }) => { markRead(id); return { ok: true }; },
    "frame.editChatMessage": ({ chatId, msgId, text }) => { const ed = <M extends { id: string; text?: string; replies?: M[] }>(m: M): M => (m.id === msgId ? { ...m, text, edited: true } : m.replies ? { ...m, replies: m.replies.map(ed) } : m); patchChat(chatId, (c) => ({ ...c, msgs: c.msgs.map(ed) })); return { ok: true }; },
    "frame.deleteChatMessage": ({ chatId, msgId }) => { const del = <M extends { id: string; text?: string; replies?: M[] }>(m: M): M => (m.id === msgId ? { ...m, text: undefined, deleted: true } : m.replies ? { ...m, replies: m.replies.map(del) } : m); patchChat(chatId, (c) => ({ ...c, msgs: c.msgs.map(del) })); return { ok: true }; },
    // One person in the demo: nobody else to tell.
    "frame.chatSignal": () => ({ ok: true }),
    "frame.askInChat": ({ chatId, msgId, agent, ask, thread, afterMs = 1200 }) => { answerInChat(chatId, msgId, agent, ask, thread, afterMs); return { ok: true }; },
    // The card payment takes a moment in the demo (Phase B: the processor's answer).
    "frame.addMoney": () => new Promise((done) => setTimeout(() => done({ ok: true }), 1600)),
    "frame.switchCompany": () => ({ ok: true, role: "owner" }),
    "frame.invite": () => ({ ok: true, emailed: true }),
    "frame.saveCompany": () => ({ ok: true }),
    "frame.saveCompetitors": ({ competitors: rows }) => { competitors = rows.map((c) => competitors.find((x) => x.domain === c.domain) ?? { slug: c.domain.split(".")[0]!, name: c.name, domain: c.domain, shared: 0, beats: 0, ai: "" }); note(["view", "frame.competitors"]); return { ok: true, total: rows.length }; },
    "frame.saveConnection": () => ({ ok: true }),
    "frame.removeConnection": () => ({ ok: true }),
    "frame.connectTool": () => ({ state: "dry-run", say: "The demo doesn't sign in to tools." }),
    "frame.saveKey": ({ key }) => ({ ok: true, masked: `••••${String(key).slice(-4)}` }),
    "frame.saveAdApp": () => ({ ok: true }),
    "frame.removeKey": () => ({ ok: true }),
    "frame.saveSetup": ({ agent, part, value }) => { demoSetup.set(`${agent}.${part}`, value); note(["view", "frame.setup"]); return { ok: true }; },
    "frame.saveBoard": () => ({ ok: true }),
    "frame.peekSite": ({ url }) => ({ ok: false, domain: String(url), site: String(url), error: "The demo doesn't open other sites" }),
    "frame.readSite": () => ({ id: "demo" }),
    "frame.confirmProfile": () => ({ ok: true }),
    "frame.saveMe": ({ name, lang }) => (lang !== undefined && name === undefined ? { ok: true, lang: lang || null } : { ok: true, name: String(name) }),
    // The demo keeps table edits in the open table (this tab).
    "table.save": () => ({ ok: true }),
    // The demo has no AI: typed asks keep their "Did you mean" answers.
    "chief.ask": () => ({ id: null }),
    "chief.askDone": () => ({ ok: true }),
    "chief.stopAsk": () => ({ ok: true }),
    "chief.runEvents": () => ({ state: "done", events: [] }),
    "chief.memoryEdit": ({ id, text }) => { memory = memory.map((n) => (n.id === id ? { ...n, text, updatedAt: new Date().toISOString() } : n)); note(["view", "chief.memory"]); return { ok: true }; },
    "chief.memoryForget": ({ id }) => { memory = memory.filter((n) => n.id !== id); note(["view", "chief.memory"]); return { ok: true }; },
    "chief.memoryAdd": ({ text, agent }) => { const at = new Date().toISOString(); memory = [{ id: `m${Date.now()}`, text, kind: "fact", agent, source: { agent: agent ?? "chief", at, mine: true, label: `Added by you · ${new Date(at).toLocaleDateString("en-US", { month: "short", day: "numeric" })}` }, updatedAt: at }, ...memory]; note(["view", "chief.memory"]); return { ok: true }; },
    "chief.memoryPin": ({ id, pinned }) => { memory = memory.map((n) => (n.id === id ? { ...n, pinned } : n)); note(["view", "chief.memory"]); return { ok: true }; },
    "chief.renameChat": () => ({ ok: true }),
    "chief.archiveChat": () => ({ ok: true }),
    "chief.deleteChat": () => ({ ok: true }),
    "chief.delegate": ({ agent, ask }) => ({ ok: true, did: `Asked ${agent}: ${ask}` }),
    "frame.scheduleBudget": () => ({ ok: true }),
    "frame.updateSchedule": ({ id, value }) => { const e = allScheduleEntries().find((x) => x.id === id); if (e) addSchedules([{ ...e, value }]); note(["view", "frame.schedules"], ["view", "frame.scheduledJobs"], ["view", "frame.activity"]); return { ok: true, nextAt: null }; },
    "frame.runSchedule": ({ id }) => ({ ok: true, jobId: `demo-${id}` }),
    "frame.skipSchedule": () => ({ ok: true, nextAt: null }),
    "frame.setRole": ({ role }) => ({ ok: true, role }),
    "frame.removeMember": ({ userId }) => ({ ok: true, removed: userId }),
    "chief.logGoal": ({ id, value }) => {
      const pb = playbooks.find((p) => p.id === id); if (!pb?.goal || !(pb.goal.kind === "custom" || pb.goal.handles === "none")) throw new Error("That goal counts its numbers itself");
      const day = new Date().toISOString().slice(0, 10);
      if (!Number.isFinite(Number(value)) || Number(value) < 0 || Number(value) > 1e12) throw new Error("Type a number of 0 or more");
      const g: Goal = { ...pb.goal, source: "logged", progress: [...(pb.goal.progress ?? []).filter((x) => x.day !== day), { day, value: Number(value) }] };
      g.review = reviewGoal(g, pb.id, day);
      playbooks = playbooks.map((p) => (p.id === id ? { ...p, goal: g, lastRun: `${day.slice(5)} · ${g.review!.line}`, ...(goalReached(g) ? { state: "off" as const } : {}) } : p)); note(["view", "chief.playbooks"]); return { ok: true };
    },
    "chief.pickPlays": ({ text }) => { const g = readGoal(String(text ?? "")); if (g?.kind !== "custom") throw new Error("Say the goal first"); return pickPlays(g.what ?? String(text)); },
    "chief.draftPlaybook": ({ text, id, change, picked }) => {
      const old = id ? playbooks.find((p) => p.id === id) : undefined;
      const words = old ? `${old.prompt}\n${change ?? ""}` : String(text ?? "");
      if (words.trim().length < 12) throw new Error("Write what the playbook should do, one step a line");
      const pb = { ...demoPlaybook(old?.id ?? `pb-${playbooks.length + 1}`, words, old?.state ?? "draft", false, picked), ...(old ? { name: old.name } : {}) };
      playbooks = old ? playbooks.map((p) => (p.id === pb.id ? pb : p)) : [pb, ...playbooks];
      note(["view", "chief.playbooks"]); return pb;
    },
    "chief.updatePlaybook": ({ id, patch }) => {
      const pb = playbooks.find((p) => p.id === id); if (!pb) throw new Error("That playbook is gone");
      if (pb.goal) {
        if (patch.state === "on" && pb.goal.plan?.state !== "approved") throw new Error("Make the plan and approve it first");
        playbooks = playbooks.map((p) => (p.id === id ? { ...p, ...(patch.name ? { name: patch.name } : {}), ...(patch.state ? { state: patch.state } : {}) } : p));
        note(["view", "chief.playbooks"]); return { ok: true };
      }
      if (patch.state === "on") { const src = pb.steps.find((x) => x.step?.startsWith("src.")); if (!src) throw new Error("Say where the people come from first (a LinkedIn page, website visitors…)"); if (src.can !== "yes") throw new Error(`Can't turn it on yet: ${src.why ?? "its first step isn't ready"}`); }
      playbooks = playbooks.map((p) => (p.id === id ? { ...p, ...(patch.name ? { name: patch.name } : {}), ...(patch.state ? { state: patch.state } : {}) } : p));
      note(["view", "chief.playbooks"]); return { ok: true };
    },
    "chief.testPlaybook": ({ id }) => { playbooks = playbooks.map((p) => (p.id === id ? { ...p, tested: demoTest(p) } : p)); note(["view", "chief.playbooks"]); return { jobId: `demo-test-${id}` }; },
    "chief.setPlaybookTrigger": (b) => { playbooks = playbooks.map((p) => (p.id === b.id ? { ...p, when: demoWhen(p.when, b.id, b) } : p)); touched(); return { ok: true }; },
    "chief.saveAgentTrigger": (b) => {
      if (!b.say?.trim()) throw new Error("Say what the agent should do");
      const id = b.trigger ?? `trg_${Date.now().toString(36)}`; const prev = agentTriggers.find((x) => x.id === id);
      const t: AgentTrigger = { id, name: b.name?.trim() || b.say.trim().split(/[.\n]/)[0]!.slice(0, 80), kind: "ask", agent: b.agent, say: b.say.trim(), when: demoWhen(prev?.when, id, b) };
      agentTriggers = prev ? agentTriggers.map((x) => (x.id === id ? t : x)) : [...agentTriggers, t]; touched(); return { id };
    },
    "chief.setTriggerOn": ({ trigger, on }) => { const t = demoTrigger({ trigger }); if (!t.when) throw new Error("That trigger is gone"); if (on && t.when.event === "page.changed" && !t.when.url) throw new Error("Add the page first"); t.set({ ...t.when, enabled: on }); touched(); return { ok: true }; },
    "chief.testPlaybookTrigger": (b) => { const t = demoTrigger(b); return t.when?.event === "reply" ? { event: "Wants a meeting: Jane Cho, Northwind Health replied (Instantly)", would: t.ask ? `${t.did}.` : `${t.did} on Jane Cho, Northwind Health.` } : t.when?.event === "crm.deal.won" ? { event: "Northwind Health won ($24,000, HubSpot)", would: `${t.did}.` } : { event: "Northwind Health moved to Demo booked from Discovery ($24,000, HubSpot)", would: `${t.did}.` }; },
    "chief.checkPlaybookPage": (b) => {
      const t = demoTrigger(b); const w = t.when; if (!w?.url) throw new Error("Add the page's address first");
      const first = !w.page?.checkedAt; const at = new Date().toISOString();
      t.set({ ...w, page: { ...w.page, checkedAt: at, ...(first ? {} : { changedAt: at }) } }); touched();
      const host = w.url.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "");
      return first ? { event: null, would: `First look at ${host.split("/")[0]} saved: a change from now on starts it.` } : { event: `${host} changed: “Pro $59 a month” added (+1 more)`, would: t.ask ? `${t.did}.` : `${t.did} on ${host.split("/")[0]}.` };
    },
    "chief.sendTestHook": (b) => { const t = demoTrigger(b); return { event: t.when?.event === "reply" ? "Test: Wants a meeting: Jane Cho, Northwind Health replied (HeyReach)" : "Test: Form from Jane Cho, Northwind Health", would: `${t.did}${t.ask ? "" : " on Jane Cho, Northwind Health"}.${t.when?.enabled ? "" : " It's off: switch it on to start."}` }; },
    "chief.newHookAddress": (b) => { const t = demoTrigger(b); const url = `https://app.example.com/api/hooks/th_demo${Date.now().toString(36)}`; if (t.when) t.set({ ...t.when, url }); touched(); return { url }; },
    "chief.removePlaybookTrigger": (b) => { demoTrigger(b).set(undefined); touched(); return { ok: true }; },
    "chief.askForStep": () => ({ ok: true }),
    "chief.editSteps": ({ id, keys, add, words }) => {
      const pb = playbooks.find((p) => p.id === id); if (!pb) throw new Error("That playbook is gone");
      const steps = editSteps(pb, { keys, ...(add ? { add } : {}), ...(words ? { words } : {}), plays: pb.goal?.kind === "custom" });
      if (!steps.length) throw new Error("Keep at least one step");
      const next: Playbook = { ...pb, steps, tested: undefined, ...(pb.goal ? { goal: { ...pb.goal, plan: undefined }, state: "off" as const } : {}) };
      playbooks = playbooks.map((p) => (p.id === id ? next : p)); note(["view", "chief.playbooks"]); return next;
    },
    "chief.finderStep": ({ id, what, links, key, price, state, on }) => {
      const pb = playbooks.find((x) => x.id === id); if (pb?.goal?.kind !== "influencers") throw new Error("That influencer playbook is gone");
      const f = finders.get(id) ?? { launches: [], people: [], o: {} }; finders.set(id, f);
      const day = new Date().toISOString().slice(0, 10);
      const done = (r: object) => { note(["view", "chief.finder"]); return r; };
      if (what === "findLaunches") { f.launches = [...f.launches, ...sampleLaunches(DEMO_CTX.offer).filter((l) => !f.launches.some((x) => x.key === l.key))]; return done({ jobId: "demo-launches" }); }
      if (what === "addLaunches") { const add = launchLinks(links ?? "").filter((l) => !f.launches.some((x) => x.key === l.key)); if (!add.length) throw new Error("No new X post links in that"); f.launches = [...f.launches, ...add]; return done({ added: add.length }); }
      if (what === "removeLaunch") { f.launches = f.launches.filter((x) => x.key !== key); return done({ removed: 1 }); }
      if (what === "readPeople") { if (!f.launches.length) throw new Error("Add launches first"); const was = new Map(f.people.map((x) => [x.key, x])); f.people = samplePeople(f.launches, `demo:${id}:${f.launches.length}`).map((x) => was.get(x.key) ?? x); return done({ jobId: "demo-people" }); }
      if (what === "askToday") {
        const add = new Set(readyToday(f.people, day, f.o).add.map((x) => x.key));
        f.people = f.people.map((x) => (add.has(x.key) ? { ...x, dmDue: day } : x)); return done({ jobId: "demo-asks" });
      }
      if (what === "sendEmails") {
        const mail = new Set(readyToday(f.people, day, f.o).email.map((x) => x.key)); if (!mail.size) throw new Error("No one with an email left to ask");
        f.people = f.people.map((x) => (mail.has(x.key) ? { ...x, state: "asked" as const, askedOn: x.askedOn ?? day, emailedOn: day } : x));
        f.o = { sender: "Instantly", campaignId: "demo-asks", inboxes: 5, perDay: 60, ...f.o }; return done({ jobId: "demo-emails" });
      }
      if (what === "warmed") { f.o = { ...f.o, warmed: on === true }; return done({ ok: true }); }
      if (what === "pick") { const k = new Set(pickWithin(f.people, pb.goal.budget ?? 0).keys); f.people = f.people.map((x) => (k.has(x.key) ? { ...x, state: "picked" as const } : x.state === "picked" ? { ...x, state: "price" as const } : x)); return done({ jobId: "demo-pick" }); }
      const p = f.people.find((x) => x.key === key); if (!p) throw new Error("That person is gone");
      if (what === "dmSent") { f.people = f.people.map((x) => (x.key === key ? { ...x, dmSentOn: day, askedOn: x.askedOn ?? day, state: x.state === "new" ? "asked" as const : x.state } : x)); return done({ ok: true }); }
      if (what === "setPrice") { const pr = readPrice(price ?? ""); if (!pr) throw new Error("Type a price, like $300 for a quote post"); f.people = f.people.map((x) => (x.key === key ? { ...x, ...pr, state: "price" as const } : x)); return done({ ok: true }); }
      f.people = f.people.map((x) => (x.key === key ? { ...x, state: state ?? x.state } : x)); return done({ ok: true });
    },
    "chief.planGoal": ({ id }) => { playbooks = playbooks.map((p) => (p.id === id && p.goal ? { ...p, goal: planned(p) } : p)); note(["view", "chief.playbooks"]); return { jobId: `demo-plan-${id}` }; },
    "chief.approvePlan": ({ id }) => {
      const pb = playbooks.find((p) => p.id === id); if (!pb?.goal?.plan || pb.goal.plan.state !== "ready") throw new Error("There's no plan waiting for a yes");
      playbooks = playbooks.map((p) => (p.id === id ? reviewed(p, p.goal!) : p)); note(["view", "chief.playbooks"]); return { jobId: `demo-approve-${id}` };
    },
    "chief.deletePlaybook": ({ id }) => { playbooks = playbooks.filter((p) => p.id !== id); note(["view", "chief.playbooks"]); return { ok: true }; },
    // A Work card's button: on the demo the card moves to Done (the server runs what it was made with).
    "chief.suggestionDone": ({ id }) => { const s = suggestions.find((x) => x.id === id); setSuggestion(id, "done"); return { ok: true, open: s?.action.open }; },
    "chief.suggestionHide": ({ id }) => { setSuggestion(id, "hidden"); return { ok: true }; },
    "chief.suggestionUndo": ({ id }) => { setSuggestion(id, "open"); return { ok: true }; },
    "chief.suggestionSpend": ({ id }) => { setSuggestion(id, "done"); return { ok: true }; },
    "chief.suggestionsRun": () => { changed(["view", "chief.suggestions"]); return { ok: true }; },
    "chief.suggestionsMute": ({ kind, on }) => { const muted = on ? [...new Set([...suggestPrefs.muted, kind])] : suggestPrefs.muted.filter((k) => k !== kind); setPrefs({ muted }); return { ok: true, muted }; },
    "chief.suggestionsQuiet": ({ from, to }) => { setPrefs({ quietFrom: from, quietTo: to }); return { ok: true }; },
    "chief.suggestionsBrief": ({ at }) => { setPrefs({ briefAt: at }); return { ok: true, briefAt: at }; },
    "chief.suggestionsKeep": () => ({ ok: true }),
    "chief.suggestionPrefsSet": (p) => { setPrefs(Object.fromEntries(Object.entries(p).filter(([, v]) => v !== undefined))); return { ok: true }; },
    "chief.pauseToday": () => { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); setPrefs({ pausedUntil: d.toISOString() }); return { until: d.toISOString() }; },
    "frame.decideWork": ({ id, choice }) => { const said = choice === "primary" ? "Done" : "Not now"; work = allWork().map((w) => (w.id === id ? { ...w, group: "done" as const, sub: said, primary: undefined, secondary: undefined } : w)); note(["view", "frame.work"], ["view", "frame.agents"]); return { ok: true, said }; },
    "frame.saveSchedule": ({ id, state }) => { schedules = schedules.map((s) => (s.id === id ? { ...s, state } : s)); note(["view", "frame.scheduledJobs"], ["view", "frame.schedules"], ["view", "frame.activity"]); return { ok: true }; },
  },
});

/* ------------------------------------------------------------------ the Library index (one endpoint, every agent) */

/** Every saved thing with its count, from the data itself, so a count never depends on another agent's screens
 *  having loaded. Areas that change a count in a session (tracking a keyword) put the live number in liveCounts. */
function libraryIndex() {
  const L = (id: string, kind: string, name: string, by: string, rows: number, updated: string, extra: Partial<LibraryIndexRow> = {}): LibraryIndexRow => ({ id, kind, name, by, rows: liveCounts.get(id) ?? rows, updated, ...extra });
  const tier = (t: number) => ABM_ACCOUNTS.filter((a) => a.tier === t).length;
  const groups = ABM_ACCOUNTS.filter((a) => ABM_PEOPLE.some((p) => p.account === a.id));
  const rows: LibraryIndexRow[] = [
    // Outbound
    ...([["legal-q1", "Legal ops Q1", 412, "Dec 5"], ["carriers", "Mid-size carriers", 210, "Dec 4"], ["hiring-dec", "Hiring-signal outbound", 38, "Mon 8:00"], ["webinar", "Webinar leads Nov", 1240, "Nov 28"], ["proc", "Procurement heads", 96, "Nov 21"], ["engagers", "Post engagers · contract redlines", 164, "Today 8:00"]] as const)
      .map(([id, name, n, updated]) => L(`ob-list-${id}`, "Lists", name, "Outbound", n, updated, { list: "outbound.list", params: { id } })),
    L("ob-accounts", "Accounts", "Outbound accounts", "Outbound", 420, "Today", { list: "outbound.accountsTable" }),
    L("ob-people", "People", "Outbound people", "Outbound", 1182, "Today", { list: "outbound.people" }),
    ...([["s1", "First line from recent news", "Dec 2"], ["s2", "Has an in-house GC (yes/no)", "Nov 28"], ["s3", "Fleet size band", "Nov 20"]] as const).map(([id, name, updated]) => L(`ob-saved-${id}`, "AI columns", name, "Outbound", 3, updated, { list: "outbound.savedColumn", params: { id } })),
    ...([["rc1", "Carrier research pack"], ["rc2", "Champion moved: new company check"]] as const).map(([id, name]) => L(`ob-recipe-${id}`, "AI columns", name, "Outbound", 1, "Dec 2", { list: "outbound.recipe", params: { id } })),
    // ABM
    L("acc-all", "Accounts", "All target accounts", "ABM", ABM_ACCOUNTS.length, "Today", { list: "abm.list.accounts" }),
    ...[1, 2, 3].map((t) => L(`acc-tier${t}`, "Accounts", `Tier ${t} accounts`, "ABM", tier(t), "Today", { list: "abm.list.accounts", params: { tier: t } })),
    L("ppl-all", "People", "Every buying group", "ABM", ABM_PEOPLE.length, "Today", { list: "abm.list.people" }),
    ...groups.map((a) => L(`ppl-${a.id}`, "People", `${a.name} buying group`, "ABM", ABM_PEOPLE.filter((p) => p.account === a.id).length, "Dec 6", { list: "abm.list.group", params: { account: a.id } })),
    // Search
    L("kw-tracked", "Keywords", "Tracked keywords", "Search & AI answers", 10, "Mon", { list: "search.tracked" }),
    L("kw-competitors", "Competitors", "Competitor rankings", "Search & AI answers", 8, "Dec 4", { list: "search.compRankings" }),
    ...SEARCH_COMPETITORS.filter((c) => c.watch).map((c) => L(`comp-${c.domain}`, "Competitors", `${c.name} · ${c.domain}`, "Search & AI answers", c.keywords, c.read, { open: `thing:${c.domain}` })),
    L("ai-prompts", "AI prompts", "Prompts we track", "Search & AI answers", 6, "Mon", { list: "search.prompts" }),
    L("landing", "Pages", "Landing pages", "Landing pages", 1, "Today", { open: "landing" }),
    L("comp-pages", "Pages", "Competitors' landing pages", "Search & AI answers", 6, "Today"),
    L("pages-site", "Pages", "fernway.io pages", "Search & AI answers", 52, "Sun", { list: "search.audit" }),
    // Media agents
    L("li-posts", "Posts", "LinkedIn posts", "LinkedIn", 15, "Today", { list: "linkedin.libraryPosts" }),
    L("li-engagers-soc2", "Lists", "Engagers: Our SOC 2 report is out", "LinkedIn", 88, "Today", { list: "linkedin.engagers" }),
    L("nl-issues", "Issues", "The Clause issues", "Newsletter", 6, "Dec 1", { list: "newsletter.libraryIssues" }),
    L("cr-approved", "Creatives", "Approved creatives", "Creatives", 6, "Dec 5", { list: "creatives.approvedList" }),
    L("cr-launch", "Creatives", "Launch creatives", "Creatives", 6, "Fri", { list: "frame.launchCreatives" }),
    L("pr-legal-press", "Lists", "Legal tech press", "PR & Media", 8, "Dec 6", { list: "pr.legalPress" }),
    L("ads-plan-competitors", "Keywords", "Google Ads plan: Competitor keywords", "Ads", 21, "Dec 6", { list: "ads.planKeywords" }),
  ];
  const byKind: Record<string, number> = {};
  for (const r of rows) byKind[r.kind] = (byKind[r.kind] ?? 0) + 1;
  return page({ items: rows.length, kinds: Object.keys(byKind).length, rows: rows.reduce((n, r) => n + r.rows, 0), schedules: allSchedules().length + triggerList().length, byKind, competitors: SEARCH_COMPETITORS.map((c) => ({ name: c.name, domain: c.domain })) }, rows);
}
