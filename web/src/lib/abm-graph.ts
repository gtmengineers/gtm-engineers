// ABM plays as a graph: blocks on a canvas (Start, Do, If, Wait until, Stop) joined by connections, plus a Runs grid
// (accounts × Do steps). Pure: who is in the play, which path each account takes, the live count on every block, a
// tidy layout, and the Do steps a published graph becomes. No React.
import { heat, rolesEngaged, type Rules } from "./abm-engine";
import { STAGES, STAGE_LABEL, ROLES, type AbmFlow, type Account, type BStep, type Play, type Priority, type Stage } from "./abm-flow";

export type GKind = "start" | "do" | "if" | "wait" | "stop";
export type CondKey = "roles" | "demo" | "pricing" | "noEb" | "prio" | "nopage";
export type GNode = {
  id: string; kind: GKind; x: number; y: number;
  tpl?: string; who?: "Agent" | "Your Claude" | "The rep"; approval?: string; uses?: string[]; onlyIf?: CondKey[];
  cond?: CondKey; n?: number; every?: boolean; until?: "visit" | "reply" | "click" | "days"; days?: number;
  start?: { stage: boolean; signal?: string; /** any of these (TRIGGERS keys) also starts it */ signals?: string[]; schedule?: string; picked: string[]; only: "all" | "1:1 and 1:few" | "1:1"; leaveDays?: number };
  /** Email: one email per person in these buying roles, written by the customer's Claude, approved in Review.
   *  who "signal": to the people behind the signal that started the play (the person who engaged), whatever their role. */
  email?: { roles: string[]; angle: string; who?: "signal" };
  /** LinkedIn task for the owner. */ task?: "connect" | "message";
  /** Update HubSpot: the ABM card's next step. */ crm?: { who: "marketing" | "sales"; text: string };
  /** Mail and Event invite: what to send, to which buying role, and the message ({first_name}, {company}). */
  mail?: { kind: "postcard" | "card" | "gift"; role?: string; message: string; gift?: { id: string; name: string; price?: number } };
};
export type GEdge = { id: string; from: string; to: string; label?: "yes" | "no" };
export type Graph = { nodes: GNode[]; edges: GEdge[] };

export const NODE_W = 210, NODE_H = 72, COL_GAP = 320, ROW_GAP = 122;
export const COND: Record<CondKey, string> = {
  roles: "Buying roles engaged", demo: "A demo request or a reply", pricing: "Pricing visits by a known person", noEb: "No economic buyer yet", prio: "Priority is 1:1 or 1:few", nopage: "No page of its own yet",
};
export const SIGNALS = ["A buying role visits pricing", "A job change in the buying group", "Hiring for the role", "Downloads the report"];
/** Every way an account can start a play; any of the ticked ones starts it. Each reads what's on the account: its
 * signals, people, deal and engagement.
 */
export const TRIGGERS: { key: string; label: string; test: (r: Rules, a: Account) => boolean }[] = (() => {
  const recent = (a: Account, days: number) => (a.signals ?? []).filter((x) => !x.ignored && Date.now() - new Date(x.at).getTime() < days * 864e5);
  const known = (x: { role?: string }) => !!x.role && x.role !== "none" && x.role !== "anonymous";
  return [
    { key: "pricing", label: "A buying role visits pricing", test: (_r, a) => recent(a, 14).some((x) => x.kind === "pricing" && known(x)) },
    { key: "ads", label: "Engages with the ads", test: (_r, a) => recent(a, 14).some((x) => x.kind === "ad") },
    { key: "people2", label: "2+ people engage in 7 days", test: (_r, a) => new Set(recent(a, 7).filter((x) => known(x) && x.kind !== "seen" && x.kind !== "found").map((x) => x.personId ?? x.who)).size >= 2 },
    { key: "champion", label: "A past champion changes jobs", test: (_r, a) => a.people.some((x) => x.joined?.usedUs) },
    { key: "newhire", label: "Someone new joins the buying group", test: (_r, a) => a.people.some((x) => x.joined && !x.joined.usedUs && Date.now() - new Date(x.joined.at).getTime() < 30 * 864e5) },
    { key: "competitor", label: "Visits a comparison page", test: (_r, a) => recent(a, 14).some((x) => /\bvs\b|compare|alternative/i.test(x.what)) },
    { key: "news", label: "Funding or hiring news", test: (_r, a) => recent(a, 14).some((x) => x.kind === "hiring" || (x.kind === "found" && /fund|raise|series|hiring|hires/i.test(x.what))) },
    { key: "quiet", label: "Goes quiet for 21 days", test: (_r, a) => (a.signals ?? []).length > 0 && !recent(a, 21).some((x) => x.kind !== "seen" && x.kind !== "found") },
    { key: "hot", label: "Engagement doubles in a week", test: (r, a) => heat(r, a).hot },
    { key: "form", label: "Fills a form or asks for a demo", test: (_r, a) => recent(a, 7).some((x) => x.kind === "demo") },
    { key: "hiring", label: "Hiring for the role", test: (_r, a) => recent(a, 30).some((x) => x.kind === "hiring") },
    // Signal plays.
    { key: "engaged_post", label: "Engages with your posts or a competitor's", test: (_r, a) => recent(a, 14).some((x) => x.tag === "engaged_post") },
    { key: "new_team", label: "Building a new team (job post)", test: (_r, a) => recent(a, 30).some((x) => x.tag === "new_team") },
    { key: "g2", label: "G2 buyer intent", test: (_r, a) => recent(a, 14).some((x) => x.tag === "g2") },
    { key: "event", label: "Going to your event (in the next 30 days)", test: (_r, a) => (a.signals ?? []).some((x) => !x.ignored && x.tag === "event" && !!x.eventAt && new Date(x.eventAt).getTime() - Date.now() <= 30 * 864e5 && new Date(x.eventAt).getTime() - Date.now() >= -864e5) },
  ];
})();
export const SCHEDULES_G = ["Every Monday", "Every Tue + Thu", "First of the month"];
export const UNTIL: Record<NonNullable<GNode["until"]>, string> = { visit: "someone visits the site", reply: "someone replies", click: "an ad click", days: "the days pass" };

const nid = () => Math.random().toString(36).slice(2, 9);
export const newId = nid;

/** Does an account meet a condition (the same engine as the stages: who counts and how old a signal is). */
export function meets(r: Rules, s: AbmFlow, a: Account, k: CondKey, n = 2): boolean {
  const sig = (a.signals ?? []).filter((x) => !x.ignored && Date.now() - new Date(x.at).getTime() < 30 * 864e5);
  switch (k) {
    case "roles": return rolesEngaged(r, a) >= n;
    case "demo": return sig.some((x) => x.kind === "demo");
    case "pricing": return sig.filter((x) => x.kind === "pricing" && x.personId).length >= n;
    case "noEb": return !a.people.some((p) => p.role === "Economic buyer");
    case "prio": return a.priority === "1:1" || a.priority === "1:few";
    case "nopage": return !s.pages.some((p) => p.accountId === a.id);
  }
}
export const condText = (x: GNode) => (x.cond === "roles" || x.cond === "pricing" ? `${COND[x.cond]}: at least ${x.n ?? 2}` : x.cond ? COND[x.cond] : "Pick a check");

export const startOf = (g: Graph) => g.nodes.find((x) => x.kind === "start");
/** Who is in the play: accounts entering its stage, ones a signal brings in, ones picked by hand; then "only for". */
export function inPlay(s: AbmFlow, p: Play, g: Graph): Account[] {
  const st = startOf(g)?.start; if (!st) return s.accounts.filter((a) => a.stage === p.stage);
  const before = (a: Account) => STAGES.indexOf(a.stage) <= STAGES.indexOf(p.stage);
  const L = s.accounts.filter((a) => (st.stage && a.stage === p.stage) || st.picked.includes(a.id)
    || (st.signal === SIGNALS[0] && before(a) && (a.signals ?? []).some((x) => x.kind === "pricing" && x.role && x.role !== "none" && x.role !== "anonymous" && Date.now() - new Date(x.at).getTime() < 14 * 864e5))
    || (st.signal === SIGNALS[1] && before(a) && a.people.some((x) => x.joined))
    || (before(a) && (st.signals ?? []).some((k) => TRIGGERS.find((t) => t.key === k)?.test(s.rules!, a))));
  const ok = (pr?: Priority) => st.only === "all" || (st.only === "1:1" ? pr === "1:1" : pr === "1:1" || pr === "1:few");
  return L.filter((a) => ok(a.priority));
}
/** Which accounts reach each block: everyone from Start, split by each If, filtered by "only run if" on the block itself. */
export function flowThrough(s: AbmFlow, p: Play, g: Graph): Record<string, Account[]> {
  const r = s.rules!; const at: Record<string, Map<string, Account>> = {}; const st = startOf(g); if (!st) return {};
  const add = (id: string, xs: Account[]) => { const m = (at[id] ??= new Map()); let grew = false; for (const a of xs) if (!m.has(a.id)) { m.set(a.id, a); grew = true; } return grew; };
  const q: [string, Account[]][] = [[st.id, inPlay(s, p, g)]]; let guard = 0;
  while (q.length && guard++ < 500) {
    const [id, xs] = q.shift()!; if (!add(id, xs)) continue;
    const node = g.nodes.find((x) => x.id === id)!; const all = [...at[id]!.values()];
    for (const e of g.edges.filter((x) => x.from === id)) {
      const pass = node.kind === "if" ? all.filter((a) => (e.label === "no") !== meets(r, s, a, node.cond ?? "roles", node.n)) : node.kind === "stop" ? [] : all;
      if (pass.length || !at[e.to]) q.push([e.to, pass]);
    }
  }
  return Object.fromEntries(Object.entries(at).map(([k, m]) => [k, [...m.values()]]));
}
/** Accounts a Do block actually runs for, after its own "only run if". */
export const runsFor = (s: AbmFlow, x: GNode, xs: Account[]) => xs.filter((a) => (x.onlyIf ?? []).every((k) => meets(s.rules!, s, a, k)));

/** Tidy up: columns by distance from Start, rows in order. */
export function tidy(g: Graph): Graph {
  const st = startOf(g); if (!st) return g;
  const depth: Record<string, number> = { [st.id]: 0 }; let changed = true, guard = 0;
  while (changed && guard++ < 50) { changed = false; for (const e of g.edges) if (depth[e.from] !== undefined && (depth[e.to] ?? -1) < depth[e.from]! + 1 && depth[e.from]! < 20) { depth[e.to] = depth[e.from]! + 1; changed = true; } }
  const cols: Record<number, string[]> = {};
  for (const x of g.nodes) { const d = depth[x.id] ?? 0; (cols[d] ??= []).push(x.id); }
  const pos: Record<string, [number, number]> = {};
  // 110 px between columns, 50 px between rows.
  for (const [d, ids] of Object.entries(cols)) { const h = ids.length * ROW_GAP; ids.forEach((id, i) => { pos[id] = [40 + +d * COL_GAP, Math.max(30, 320 - h / 2 + i * ROW_GAP)]; }); }
  return { ...g, nodes: g.nodes.map((x) => ({ ...x, x: pos[x.id]![0], y: pos[x.id]![1] })) };
}

/** The published graph's Do blocks, in order from Start, become the play's columns in Runs. */
export function doOrder(g: Graph): GNode[] {
  const st = startOf(g); if (!st) return []; const seen = new Set<string>(); const out: GNode[] = []; const q = [st.id];
  while (q.length) { const id = q.shift()!; if (seen.has(id)) continue; seen.add(id); const x = g.nodes.find((y) => y.id === id); if (x?.kind === "do") out.push(x); for (const e of g.edges.filter((y) => y.from === id)) q.push(e.to); }
  return out;
}
/** Blocks Start can't reach, and Ifs missing a path: what stops a publish. */
export function problems(g: Graph): string[] {
  const st = startOf(g); if (!st) return ["No Start block"];
  const seen = new Set<string>(); const q = [st.id]; while (q.length) { const id = q.shift()!; if (seen.has(id)) continue; seen.add(id); for (const e of g.edges.filter((y) => y.from === id)) q.push(e.to); }
  const out: string[] = []; const loose = g.nodes.filter((x) => !seen.has(x.id)).length;
  if (loose) out.push(`${loose} ${loose === 1 ? "block isn’t" : "blocks aren’t"} connected to Start`);
  for (const x of g.nodes.filter((y) => y.kind === "if")) for (const l of ["yes", "no"] as const) if (!g.edges.some((e) => e.from === x.id && e.label === l)) out.push(`An If has no “${l}” path`);
  if (!g.nodes.some((x) => x.kind === "do")) out.push("Add at least one Do block");
  return [...new Set(out)];
}

/** A play's older straight-line steps as a graph. */
export function graphFromFlow(p: Play, flow: BStep[]): Graph {
  const nodes: GNode[] = [{ id: "start", kind: "start", x: 40, y: 260, start: { stage: true, picked: [], only: "all", leaveDays: 45 } }];
  const edges: GEdge[] = []; let prev = "start", label: GEdge["label"];
  for (const b of flow) {
    if (b.kind === "when" || b.kind === "after") continue;
    const id = b.id === "start" ? `n-${b.id}` : b.id;
    nodes.push(b.kind === "do" ? { id, kind: "do", x: 0, y: 0, tpl: b.tpl, who: b.who, approval: b.approval, uses: b.uses, onlyIf: b.only === "1:1 and 1:few" || b.only === "1:1" ? ["prio"] : [] }
      : b.kind === "wait" ? { id, kind: "wait", x: 0, y: 0, until: "days", days: b.days ?? 2 } : { id, kind: "if", x: 0, y: 0, cond: "roles", n: 2 });
    edges.push({ id: nid(), from: prev, to: id, label }); label = b.kind === "if" ? "yes" : undefined; prev = id;
  }
  return tidy({ nodes, edges });
}
/** The demo's v4 draft of "Win the buying group", as drawn on the canvas board. */
export function groupDraft(): Graph {
  const n = (id: string, kind: GKind, x: number, y: number, o: Partial<GNode> = {}): GNode => ({ id, kind, x, y, ...o });
  return {
    nodes: [n("start", "start", 40, 260, { start: { stage: true, signal: SIGNALS[0], picked: ["tidehealth"], only: "all", leaveDays: 45 } }),
      n("people", "do", 290, 130, { tpl: "people", who: "Agent" }), n("research", "do", 290, 390, { tpl: "research", who: "Agent" }),
      n("if1", "if", 540, 260, { cond: "roles", n: 2 }), n("tell", "do", 790, 100, { tpl: "tell", who: "Agent" }),
      n("w1", "wait", 790, 340, { until: "visit", days: 7 }), n("page", "do", 790, 560, { tpl: "page", who: "Your Claude", approval: "Ana R. approves", uses: ["Research: how we can help", "Latest findings", "Buying group names"], onlyIf: ["prio"] })],
    edges: [{ id: "e1", from: "start", to: "people" }, { id: "e2", from: "start", to: "research" }, { id: "e3", from: "people", to: "if1" }, { id: "e4", from: "research", to: "if1" },
      { id: "e5", from: "if1", to: "tell", label: "yes" }, { id: "e6", from: "if1", to: "w1", label: "no" }, { id: "e7", from: "w1", to: "page" }],
  };
}
export const nextStageLabel = (st: Stage) => STAGE_LABEL[STAGES[Math.min(STAGES.length - 1, STAGES.indexOf(st) + 1)]!];
export const ROLE_LIST = ROLES;

// ---- Ready-made plays: the older account plays' 12 templates, drawn on the canvas -----------------------------------
type TStep = Partial<GNode> & { kind: GKind };
export type PlayTemplate = { key: string; name: string; description: string; stage: Stage; start: NonNullable<GNode["start"]>; steps: TStep[] };
const st = (o: Partial<NonNullable<GNode["start"]>>): NonNullable<GNode["start"]> => ({ stage: false, picked: [], only: "all", leaveDays: 45, ...o });
const em = (roles: string[], angle: string): TStep => ({ kind: "do", tpl: "email", who: "Your Claude", email: { roles, angle } });
const doS = (tpl: string, o: Partial<GNode> = {}): TStep => ({ kind: "do", tpl, ...o });
export const PLAY_TEMPLATES: PlayTemplate[] = [
  { key: "tier1_pricing", name: "Tier 1 visits pricing", description: "Tell the owner and email the buyer with a customer result", stage: "interested", start: st({ signals: ["pricing"], only: "1:1" }), steps: [doS("tell"), em(["Economic buyer"], "a customer result like theirs")] },
  { key: "champion_moved", name: "Champion changed jobs", description: "A personal note to a past champion at their new company", stage: "target", start: st({ signals: ["champion"] }), steps: [em(["Champion"], "a personal note: congratulations, and how we helped before")] },
  { key: "buying_group", name: "Buying group forming", description: "Two or more people this week: one email per person", stage: "aware", start: st({ signals: ["people2"] }), steps: [em(["Champion", "Economic buyer", "Technical"], "what each role cares about")] },
  { key: "ads_engaged", name: "Engaged on ads", description: "A Connect on LinkedIn task for the owner", stage: "aware", start: st({ signals: ["ads"] }), steps: [doS("linkedin", { task: "connect" })] },
  { key: "score_crossed", name: "Engagement doubled", description: "Tell the owner, email, then a LinkedIn message if no reply", stage: "interested", start: st({ signals: ["hot"] }), steps: [doS("tell"), em(["Champion"], "what they've been reading"), { kind: "wait", until: "reply", days: 3 }, doS("linkedin", { task: "message" })] },
  { key: "gone_quiet", name: "Gone quiet", description: "A useful resource with no ask, then back into ads", stage: "aware", start: st({ signals: ["quiet"] }), steps: [em(["Champion"], "a useful resource, no ask"), doS("aud")] },
  { key: "new_hire", name: "New hire in the buying group", description: "Connect, then a welcome note two days later", stage: "aware", start: st({ signals: ["newhire"] }), steps: [doS("linkedin", { task: "connect" }), { kind: "wait", until: "days", days: 2 }, em(["User", "Champion"], "a short welcome note")] },
  { key: "competitor_visit", name: "Comparison page visit", description: "They compare you: tell the owner and email how you differ", stage: "interested", start: st({ signals: ["competitor"] }), steps: [doS("tell"), em(["Champion"], "how we differ, without naming anyone")] },
  { key: "news", name: "Funding or hiring news", description: "A timely note on their news, then LinkedIn", stage: "target", start: st({ signals: ["news"] }), steps: [em(["Economic buyer"], "their news and what usually comes next"), { kind: "wait", until: "reply", days: 3 }, doS("linkedin", { task: "connect" })] },
  { key: "open_deal", name: "Open deal support", description: "Ads, their page and a note to the owner while the deal is worked", stage: "opportunity", start: st({ stage: true }), steps: [doS("aud"), doS("case", { who: "Your Claude" }), doS("tell")] },
  { key: "one_to_one", name: "1:1 program", description: "Pick accounts by hand: they move to 1:1 with their own page and ads", stage: "target", start: st({}), steps: [doS("program"), doS("page", { who: "Your Claude" })] },
  { key: "closed_lost", name: "Closed-lost, back again", description: "Add closed-lost accounts by hand: what changed since, then an email", stage: "target", start: st({}), steps: [doS("research"), em(["Champion"], "what changed since we last spoke")] },
  // Signal plays. Every email first passes the two checks: still works there, not already talking.
  { key: "engaged_post", name: "Engaged with us or a competitor", description: "Someone at an account comments on or reacts to your posts or a competitor's: an email that picks up the post", stage: "aware",
    start: st({ signals: ["engaged_post"] }), steps: [{ ...em([], "the post they engaged with: add one useful point to it, then one easy question"), email: { roles: [], angle: "the post they engaged with: add one useful point to it, then one easy question", who: "signal" } }] },
  { key: "new_team", name: "Building a new team", description: "A job post reads as a new team, names a tool you replace, or pays well: find who it reports to and email them", stage: "target",
    start: st({ signals: ["new_team"] }), steps: [doS("people"), { kind: "wait", until: "days", days: 1 }, em(["Economic buyer", "Champion"], "the new team in their job post: what teams like it set up first")] },
  { key: "g2_intent", name: "G2 buyer intent", description: "They research your category on G2 (your own G2 key): tell the owner, then email the buyer", stage: "aware",
    start: st({ signals: ["g2"] }), steps: [doS("tell"), em(["Economic buyer", "Champion"], "what buyers in their spot compare, and the one thing that decides it")] },
  { key: "before_event", name: "Before the event", description: "Accounts on an event's exhibitor or speaker list: emails that book a meeting for event week", stage: "target",
    start: st({ signals: ["event"] }), steps: [em(["Champion", "Economic buyer"], "meeting at the event: a 20-minute slot during event week"), { kind: "wait", until: "reply", days: 4 }, doS("linkedin", { task: "connect" })] },
];
/** A template as a draft graph: Start, then its steps in a line. */
export function graphFromTemplate(t: PlayTemplate): Graph {
  const nodes: GNode[] = [{ id: "start", kind: "start", x: 40, y: 260, start: { ...t.start, picked: [...t.start.picked] } }];
  const edges: GEdge[] = []; let prev = "start";
  for (const x of t.steps) { const id = nid(); nodes.push({ x: 0, y: 0, onlyIf: [], ...x, id } as GNode); edges.push({ id: nid(), from: prev, to: id }); prev = id; }
  return tidy({ nodes, edges });
}

// ---- Who changes a play's shape ------------------------------------------------------------------------------------
// Plays are built by our team. A customer may change the Start block (what starts it, the schedule, accounts picked),
// turn plays on, publish or discard a draft our team prepared, and add a ready-made play. Blocks, connections and step
// settings are the team's. The shape below ignores ids, positions and the Start block's settings.
const sortKeys = (v: unknown): unknown => (Array.isArray(v) ? v.map(sortKeys) : v && typeof v === "object" ? Object.fromEntries(Object.keys(v as object).sort().filter((k) => (v as any)[k] !== undefined).map((k) => [k, sortKeys((v as any)[k])])) : v);
const nodeSig = (n: GNode) => { const rest: Record<string, unknown> = { ...n }; delete rest.id; delete rest.x; delete rest.y; delete rest.start; return JSON.stringify(sortKeys(rest)); };
/** A graph's shape: its blocks (what each does) and how they connect, the same whatever the ids or layout. */
export function graphShape(g: Graph | undefined | null): string {
  if (!g || !g.nodes?.length) return "";
  const by = new Map(g.nodes.map((n) => [n.id, n]));
  const order: GNode[] = []; const seen = new Set<string>();
  const queue = g.nodes.filter((n) => n.kind === "start").sort((a, b) => nodeSig(a).localeCompare(nodeSig(b)));
  while (queue.length) {
    const n = queue.shift()!; if (seen.has(n.id)) continue; seen.add(n.id); order.push(n);
    const next = g.edges.filter((e) => e.from === n.id).map((e) => ({ l: e.label ?? "", t: by.get(e.to) })).filter((x) => x.t && !seen.has(x.t.id))
      .sort((a, b) => a.l.localeCompare(b.l) || nodeSig(a.t!).localeCompare(nodeSig(b.t!)));
    for (const x of next) queue.push(x.t!);
  }
  order.push(...g.nodes.filter((n) => !seen.has(n.id)).sort((a, b) => nodeSig(a).localeCompare(nodeSig(b))));
  const ix = new Map(order.map((n, i) => [n.id, i]));
  const edges = g.edges.filter((e) => ix.has(e.from) && ix.has(e.to)).map((e) => `${ix.get(e.from)}>${ix.get(e.to)}${e.label ? `:${e.label}` : ""}`).sort();
  return JSON.stringify({ n: order.map(nodeSig), e: edges });
}

export const NOT_BUILDER_ABM = "Plays are built by your GTM Engineers team · Ask for a play";
/** Refuses a customer's save that changes a play's shape (null = fine). Compares the plays before and after. */
export function customerPlayChange(before: { plays?: Play[] } | null | undefined, after: { plays?: Play[] }): string | null {
  const old = new Map((before?.plays ?? []).map((p) => [p.id, p]));
  const next = after.plays ?? [];
  // A new document, or one started over (none of the old plays left): setup makes its plays.
  if (!old.size || !next.some((p) => old.has(p.id))) return null;
  const ready = new Set(PLAY_TEMPLATES.map((t) => graphShape(graphFromTemplate(t))));
  for (const p of next) {
    const o = old.get(p.id);
    const now = [graphShape(p.gdraft), graphShape(p.graph)].filter(Boolean);
    if (!o) { if (now.every((s) => ready.has(s))) continue; return NOT_BUILDER_ABM; }   // ready-made is fine; blank isn't
    if (!o.graph?.nodes?.length && !o.gdraft) continue;   // drawn for the first time from its older steps
    const was = new Set([graphShape(o.gdraft), graphShape(o.graph)]);
    if (now.some((s) => !was.has(s))) return NOT_BUILDER_ABM;
  }
  for (const id of old.keys()) if (!next.some((p) => p.id === id)) return NOT_BUILDER_ABM;
  return null;
}
