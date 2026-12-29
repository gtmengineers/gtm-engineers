// Playbooks written in plain English. The steps we can run today (the catalogue), and the reader that
// turns a customer's words into steps: each line becomes the steps it asks for, tagged can do / partly / not possible,
// with the reason. It never invents a step: words that match nothing are "not possible yet". The server first asks the
// company's AI to map the words onto this same catalogue and checks its answer here; with AI off this reader alone.
// Shared by the server (pipeline/b/playbook-jobs.ts, pipeline/actions/playbooks.ts) and the demo.
// A playbook that names a goal (followers, an ads budget, influencer prices) becomes a goal playbook (lib/goals.ts).
import { EXTRA_STEPS, GOAL_STEPS, goalName, goalStepOf, readGoal, type Goal, type GoalStepId } from "./goals";
import { msg } from "@/lib/i18n";
import { pickPlays, playOf, PLAYS, playStep, type Picked, type PlayAgent } from "./any-goal";

export type StepId =
  | "src.engagers" | "src.visitors" | "src.jobChange" | "src.hiring"
  | "find.company" | "split.internal" | "judge.icp" | "find.email"
  | "todo.connect" | "todo.email" | "abm.add" | "ads.air" | "tell.team";
export type Can = "yes" | "partly" | "no";
export type CatalogueStep = {
  id: StepId; agent: PlayAgent; label: string; often: string; cost?: string; can: Can;
  /** Why it's only partly possible, or the limit people should know. */ note?: string;
  /** Steps that must come before it (added for the customer when missing, and said so). */ needs?: StepId[];
};

export const CATALOGUE: CatalogueStep[] = [
  { id: "src.engagers", agent: "outbound", label: "Watch a LinkedIn profile or page: who likes and comments", often: "Daily", cost: "$0.01 a person", can: "yes", note: "Posts from the last 3 days, new people only" },
  { id: "src.visitors", agent: "abm", label: "Companies visiting your website", often: "At the team review", can: "partly", note: "Connect your website-visitor tool first" },
  { id: "src.jobChange", agent: "abm", label: "Past champions who changed jobs", often: "Weekly", cost: "$0.05 a person", can: "partly", note: "Not in playbooks yet: ABM's champion play does it today" },
  { id: "src.hiring", agent: "abm", label: "Target accounts hiring for a role", often: "Weekly", cost: "$0.02 an account", can: "partly", note: "Not in playbooks yet: ABM's hiring signal does it today" },
  { id: "find.company", agent: "outbound", label: "Find each person's company", often: "Each run", can: "yes", note: "From their LinkedIn profile" },
  { id: "split.internal", agent: "outbound", label: "Leave out the page's own employees", often: "Each run", can: "yes", note: "Internal people are counted, never contacted", needs: ["find.company"] },
  { id: "judge.icp", agent: "outbound", label: "Judge ICP fit and set the tier", often: "Each run", can: "yes", note: "Checked against your ideal customers. Each one sets the tier." },
  { id: "find.email", agent: "outbound", label: "Find work emails", often: "Each run", cost: "$0.03 a found email", can: "yes" },
  { id: "todo.connect", agent: "outbound", label: "Rep to-do: send a LinkedIn connect request", often: "Each run", can: "yes", note: "LinkedIn doesn't allow automatic requests, so your rep gets a to-do to send it" },
  { id: "todo.email", agent: "outbound", label: "Rep's email, written by your AI, approved before it goes", often: "Each run", can: "yes", needs: ["find.email"] },
  { id: "abm.add", agent: "abm", label: "Add the company to ABM and find its buying group", often: "Each run", cost: "$0.40 a person found", can: "yes", needs: ["judge.icp"] },
  { id: "ads.air", agent: "ads", label: "LinkedIn ads to the buying group (air cover by tier)", often: "At the team review", can: "partly", note: "Targets by job title for now. Named-company targeting comes once LinkedIn approves it.", needs: ["abm.add"] },
  { id: "tell.team", agent: "chief", label: "Tell the team what the run found (on Work)", often: "Each run", can: "yes" },
];
// Goals' plans can name people steps added to them (no import cycle: goals.ts doesn't import this file).
EXTRA_STEPS.push(...CATALOGUE.map((c) => ({ id: c.id, label: c.label, agent: c.agent })), ...PLAYS.map((p) => ({ id: p.id, label: p.name, agent: p.agent, line: p.line })));
// Every agent's plays are steps too (any goal, and "Add a step" on any playbook).
export const stepOf = (id: string): Omit<CatalogueStep, "id" | "needs"> & { id: string; needs?: StepId[] } | undefined => {
  const c = CATALOGUE.find((s) => s.id === id) ?? goalStepOf(id);
  if (c) return c;
  const p = playOf(id);
  return p ? playStep(p) : undefined;
};

export type PStep = { key: string; /** A catalogue step, a goal step or a play id ("pr.podcasts"). */ step: StepId | GoalStepId | string | null; says: string; can: Can; why?: string; added?: boolean; agent: CatalogueStep["agent"] | null };
export type PlaybookTest = { at: string; counts: { key: string; label: string; n: number; line?: string }[]; sample: { name: string; title: string; company: string; kept: string }[] };
/** "When something happens": a CRM event, a form or webhook, or a reply that runs the playbook. */
export type PlaybookTrigger = { event: "crm.deal.created" | "crm.deal.stage" | "crm.deal.won" | "crm.deal.lost" | "webhook" | "reply" | "page.changed"; stages?: string[]; minAmount?: number;
  /** A form or webhook: its address (the key is in it), and "only if a field holds this text". */ url?: string; field?: string; contains?: string;
  /** A reply: only these kinds (interested, meeting …; the inbox's words in REPLY_KINDS); none = any. */ intents?: string[];
  /** A page (url is the page then): the paid reader for pages that need a browser, and the last look. */ paid?: boolean; page?: { checkedAt?: string; changedAt?: string; error?: string }; dailyCap: number; budgetId: string | null; enabled: boolean;
  /** The last event it ran for (or why not), in words. */ last?: string };
/** A trigger as Schedules & triggers lists it (step 6): one that runs a playbook, or one that asks an agent. */
export type AgentTrigger = { id: string; name: string; kind: "playbook" | "ask"; playbook?: { id: string; name: string; state: Playbook["state"] }; agent?: string; say?: string; when: PlaybookTrigger };
const KIND_WORDS: Record<string, string> = { interested: "interested", meeting: "wants a meeting", more_info: "wants more info", price: "asks the price", wrong_person: "wrong person", not_now: "not now", no: "no", opt_out: "opted out", ooo: "out of office", left: "left the company", other: "needs a look" };
const host = (u?: string) => { try { const x = new URL(u!); return `${x.hostname.replace(/^www\./, "")}${x.pathname === "/" ? "" : x.pathname.replace(/\/$/, "")}`; } catch { return u ?? ""; } };
/** A trigger's "When" in one line: "When a deal moves to Demo booked, $5,000 or more". */
export function whenLine(w: PlaybookTrigger): string {
  const amt = w.minAmount ? `, $${w.minAmount.toLocaleString("en-US")} or more` : "";
  const st = w.stages?.length ? w.stages.join(" or ") : "";
  switch (w.event) {
    case "crm.deal.stage": return `When a deal moves${st ? ` to ${st}` : " stage"}${amt}`;
    case "crm.deal.created": return `When a new deal comes in${st ? ` at ${st}` : ""}${amt}`;
    case "crm.deal.won": return `When a deal is won${amt}`;
    case "crm.deal.lost": return `When a deal is lost${amt}`;
    case "webhook": return `When a form or webhook arrives${w.contains ? `, if ${w.field || "it"} mentions “${w.contains}”` : ""}`;
    case "reply": return `When a reply comes in${w.intents?.length ? `: ${w.intents.map((k) => KIND_WORDS[k] ?? k).join(", ")}` : ""}`;
    case "page.changed": return `When ${w.url ? host(w.url) : "a page"} changes${w.contains ? `, if it mentions “${w.contains}”` : ""}`;
  }
}

export type Playbook = { id: string; name: string; prompt: string; steps: PStep[]; state: "draft" | "on" | "off"; url?: string; tested?: PlaybookTest; lastRun?: string; createdAt: string; /** Goal playbooks only. */ goal?: Goal;
  /** Runs when a CRM event happens. */ when?: PlaybookTrigger;
  /** What its runs did, newest first (jobs for this playbook). */ activity?: { at: string; what: string; state: "done" | "failed" | "running" | "queued" }[] };

// What each step answers to. Order matters inside a line: steps come out in catalogue order.
const WORDS: [StepId, RegExp][] = [
  ["src.engagers", /^(?=.*linkedin)(?=.*\b(engag\w*|lik(e|es|ers)|comment\w*|react\w*|track\w*|watch\w*)\b)|\b(engagers|likers|commenters)\b/i],
  ["src.visitors", /\b(visit\w*|website traffic|on (our|my) (site|website))\b/i],
  ["src.jobChange", /\b(changed? jobs?|job changes?|new job|moved to a new)\b/i],
  ["src.hiring", /\b(hiring|job posts?|open roles?)\b/i],
  ["find.company", /\b(which company|their compan(y|ies)|company they|identify[^.]*compan|where they work)\b/i],
  ["split.internal", /\b(internal|external|own staff|their employees)\b/i],
  ["judge.icp", /\b(icp|fit|qualif\w*|score them)\b/i],
  ["find.email", /\b(find(ing)? (out )?(their )?(work )?emails?|email address\w*)\b/i],
  ["todo.connect", /\bconnect(ion)? requests?|\bconnect with\b/i],
  ["todo.email", /\b(send|write)[^.]{0,30}\bemails?\b|\bemail them\b/i],
  ["abm.add", /\b(buying (committee|group)|that account|the account|identify(ing)? (that|the) account|abm)\b/i],
  ["ads.air", /\b(ads?|air cover|campaigns?)\b/i],
  ["tell.team", /\b(slack|team chat|tell the team|notify)\b/i],
];
// Things people ask for that we can't do, with what to do instead.
const NOT: [RegExp, string][] = [
  [/\b(auto(matically)?|bot)\b[^.]{0,40}\b(connect|message|dm|inmail)/i, "LinkedIn lets no tool send messages or requests: the rep gets a to-do instead"],
  [/\b(dm|inmail|direct message)\b/i, "LinkedIn lets no tool send messages: the rep gets a to-do instead"],
  [/\b(cold call|phone|call them|ring)\b/i, "We can't make calls yet"],
  [/\b(twitter|x\.com|reddit|instagram|tiktok|facebook group)\b/i, "We can only find people on LinkedIn for now"],
  [/\b(comment on|reply to) their posts?\b/i, "Agents don't comment on other people's posts"],
];
const HANDOFF = /\b(push|hand|pass)\w*[^.]{0,20}\bsales\b|\bsales (to )?(start|take|step)/i;

/** The customer's words, one ask per line ("1." lists, bullets, or sentences). */
export function linesOf(text: string): string[] {
  const byLine = text.split(/\n+/).map((l) => l.replace(/^\s*(\d+[.)]|[-*•])\s*/, "").trim()).filter(Boolean);
  const out = byLine.length > 1 ? byLine : text.split(/(?<=[.!?])\s+(?=[A-Z])/).map((s) => s.trim()).filter(Boolean);
  return out.slice(0, 30);
}
export const linkIn = (text: string) => text.match(/https?:\/\/(www\.)?linkedin\.com\/(in|company)\/[\w%-]+\/?/i)?.[0];

/** Words → steps, checked against the catalogue. `ai` is the company AI's mapping (line index → step ids), if any. */
export function readPlaybook(text: string, ai?: { line: number; steps: string[] }[], now = new Date(), picked?: Picked): { steps: PStep[]; url?: string; name: string; goal?: Goal } {
  const lines = linesOf(text);
  const goal = readGoal(text, now);
  if (goal?.kind === "custom") return { steps: customSteps(goal, picked ?? pickPlays(goal.what ?? text)), name: goalName(goal), goal };
  if (goal) {
    // A goal playbook: its kind's steps, in order. Only asks we can't do are added from the lines (auto comments, DMs).
    const steps: PStep[] = GOAL_STEPS[goal.kind].filter((c) => c.id !== "g.ads.grow" || goal.budget).map((c) => ({ key: c.id, step: c.id, says: lines[0] ?? text, can: c.can, ...(c.note ? { why: c.note } : {}), agent: c.agent }));
    lines.forEach((line, i) => {
      if (/(auto(matically)?|bot)[^.]{0,40}(comment|reply|dm|message|follow)/i.test(line)) steps.push({ key: `l${i}-no`, step: null, says: line, can: "no", why: "X, LinkedIn and Instagram don't allow automatic messages. You'll get a to-do with drafts ready to send.", agent: null });
    });
    return { steps, name: goalName(goal), goal };
  }
  const url = linkIn(text);
  const steps: PStep[] = [];
  const have = new Set<string>();
  lines.forEach((line, i) => {
    const no = NOT.find(([re]) => re.test(line));
    let ids = (ai?.find((x) => x.line === i)?.steps ?? []).filter((id): id is StepId => !!stepOf(id));
    if (!ids.length) ids = WORDS.filter(([, re]) => re.test(line)).map(([id]) => id);
    if (!ids.length && HANDOFF.test(line)) ids = ["todo.connect"];
    // A line that only repeats steps already in ("Scrape the likers and commenters") adds nothing.
    if (ids.length && ids.every((id) => have.has(id)) && !no) return;
    ids = CATALOGUE.map((c) => c.id).filter((id) => ids.includes(id) && !have.has(id));
    if (no && !ids.length) { steps.push({ key: `l${i}`, step: null, says: line, can: "no", why: no[1], agent: null }); return; }
    // A line that only gives the page link ("The page is https://…") is a setting, not a step.
    if (!ids.length && linkIn(line)) return;
    if (!ids.length) { if (!/^(this is|so|then|and|the next step is)\b.{0,12}$/i.test(line)) steps.push({ key: `l${i}`, step: null, says: line, can: "no", why: "We can't do this yet. Ask our team to build it.", agent: null }); return; }
    for (const id of ids) {
      const c = stepOf(id)!;
      have.add(id);
      const why = id === "src.engagers" && !url ? "Paste the page you want to watch" : c.note;
      steps.push({ key: `l${i}-${id}`, step: id, says: line, can: id === "src.engagers" && !url ? "partly" : c.can, ...(why ? { why } : {}), agent: c.agent });
    }
    if (no) steps.push({ key: `l${i}-no`, step: null, says: line, can: "no", why: no[1], agent: null });
  });
  // Steps a later one needs, added in front of it and said so.
  for (let k = 0; k < steps.length; k++) {
    const need = (stepOf(steps[k]!.step ?? "")?.needs ?? []).filter((n) => !have.has(n));
    for (const n of need) { const c = stepOf(n)!; have.add(n); steps.splice(k, 0, { key: `add-${n}`, step: n, says: `(added for you: ${stepOf(steps[k]!.step!)!.label.toLowerCase()} needs it)`, can: c.can, ...(c.note ? { why: c.note } : {}), added: true, agent: c.agent }); k++; }
  }
  const src = steps.find((s) => s.step?.startsWith("src."));
  const last = steps.find((s) => s.step?.startsWith("todo.")) ?? [...steps].reverse().find((s) => s.step && !s.step.startsWith("src."));
  // Named by what it does for them, short enough for the sidebar: "Reach Acme Legal's audience".
  const reach = /^(todo\.|abm\.|ads\.)/.test(last?.step ?? "") ? "Reach" : "Track";
  const names: Record<string, string> = { "src.engagers": url ? `${reach} ${nameFromLink(url)}'s audience` : `${reach} people engaging on LinkedIn`, "src.visitors": reach === "Reach" ? "Follow up with website visitors" : "Track website visitors",
    "src.jobChange": `${reach} champions who changed jobs`, "src.hiring": `${reach} companies that are hiring` };
  const name = names[src?.step ?? ""] ?? "New playbook";
  return { steps, url, name };
}
/** Any goal's steps: the plays picked for it, the parts nothing covers (can't do yet, with why), then the weekly check. */
export function customSteps(g: Goal, picked: Picked): PStep[] {
  const out: PStep[] = picked.steps.map((x) => { const st = stepOf(x.id)!; return { key: x.id, step: x.id, says: x.why ?? st.note ?? st.label, can: st.can, ...(st.can === "partly" && st.note ? { why: st.note.split(" · ").at(-1) } : {}), agent: st.agent }; });
  picked.missing.forEach((m, i) => out.push({ key: `m${i}`, step: null, says: m.part, can: "no", why: m.why, agent: null }));
  const rv = GOAL_STEPS.custom[0]!;
  out.push({ key: rv.id, step: rv.id, says: g.what ?? rv.label, can: rv.can, ...(rv.note ? { why: rv.note } : {}), agent: rv.agent });
  return out;
}
/** "https://www.linkedin.com/company/acme-legal/" → "Acme Legal". */
export function nameFromLink(url: string) {
  const slug = url.replace(/\/$/, "").split("/").pop() ?? "";
  return decodeURIComponent(slug).replace(/-\d+$/, "").split(/[-_]+/).filter(Boolean).map((w) => w[0]!.toUpperCase() + w.slice(1)).join(" ") || "LinkedIn";
}
export const counts = (p: Pick<Playbook, "steps">) => ({ yes: p.steps.filter((s) => s.can === "yes").length, partly: p.steps.filter((s) => s.can === "partly").length, no: p.steps.filter((s) => s.can === "no").length });

/** The owner's example, one of the ways to start. */
export const EXAMPLES: { name: string; text: string }[] = [
  { name: msg("Reach a competitor's audience"), text: "1. Track this competitor's LinkedIn page daily to see who engages: https://www.linkedin.com/company/acme-legal/\n2. Scrape the likers and commenters.\n3. Identify which company they belong to.\n4. Split them into internal (the competitor's own staff) and external.\n5. Judge how much of an ICP fit the external folks are.\n6. Push the ICP fits to sales: send a connect request, identify the account and its buying committee, and run ads." },
  { name: msg("Follow up with website visitors"), text: "1. Companies visiting our website.\n2. Judge their ICP fit.\n3. Add the good fits to ABM with their buying committee and run air cover ads.\n4. Reps send a connect request and an email." },
  { name: msg("Reach champions who changed jobs"), text: "1. Past champions who changed jobs.\n2. Judge if the new company is an ICP fit.\n3. Find their work email and have the rep send an email." },
];

/** Every step a playbook can use, people steps and goal steps (the "Add a step" list). Nothing is fixed: any step can be
 *  added to any playbook, removed or moved. */
export function allSteps(): { id: string; label: string; agent: CatalogueStep["agent"]; often: string; cost?: string; can: Can; note?: string }[] {
  return [...CATALOGUE, ...Object.values(GOAL_STEPS).flat(), ...PLAYS.filter((p) => !/\.(setup|connect|metaconnect|gads|invite|pays|operators|autonomy|ask)$/.test(p.id)).map(playStep)];
}
/** The person's own step list: `keys` in the order they want (anything left out is removed), `add` new step ids at the
 *  end, `words` a step described in their words (read against the catalogue; "not possible" when nothing fits).
 *  Steps a kept step needs are added back in front of it and said so. */
export function editSteps(p: Pick<Playbook, "steps" | "url">, o: { keys: string[]; add?: string[]; words?: string; /** Any goal: words become plays. */ plays?: boolean }): PStep[] {
  const byKey = new Map(p.steps.map((x) => [x.key, x]));
  const out: PStep[] = o.keys.map((k) => byKey.get(k)).filter((x): x is PStep => !!x);
  const have = new Set(out.map((x) => x.step).filter(Boolean) as string[]);
  // Removing a step another kept step needs: say which, rather than quietly putting it back.
  for (const gone of p.steps.filter((x) => x.step && !have.has(x.step))) {
    const user = out.find((x) => (stepOf(x.step ?? "")?.needs ?? []).includes(gone.step as StepId));
    if (user) throw Object.assign(new Error(`“${stepOf(user.step!)!.label}” needs this step: remove that one first`), { status: 400 });
  }
  for (const id of o.add ?? []) {
    const c = stepOf(id);
    if (!c || have.has(id)) continue;
    have.add(id);
    const engNoLink = id === "src.engagers" && !p.url;
    out.push({ key: `u-${id}-${out.length}`, step: c.id as PStep["step"], says: "(you added this)", can: engNoLink ? "partly" : c.can, ...(engNoLink ? { why: "Paste the page you want to watch" } : c.note ? { why: c.note } : {}), agent: c.agent });
  }
  if (o.words?.trim()) {
    const r = o.plays ? { steps: customSteps({ kind: "custom", target: 1, unit: "done", channels: [] }, pickPlays(o.words.trim())).slice(0, -1) } as { steps: PStep[]; goal?: Goal } : readPlaybook(o.words.trim());
    for (const x of r.goal ? [] : r.steps) {
      if (x.step && have.has(x.step)) continue;
      if (x.step) have.add(x.step);
      out.push({ ...x, key: `w-${out.length}-${x.key}` });
    }
  }
  for (let k = 0; k < out.length; k++) {
    const need = (stepOf(out[k]!.step ?? "")?.needs ?? []).filter((n) => !have.has(n));
    for (const n of need) { const c = stepOf(n)!; have.add(n); out.splice(k, 0, { key: `add-${n}`, step: n, says: `(added for you: ${stepOf(out[k]!.step!)!.label.toLowerCase()} needs it)`, can: c.can, ...(c.note ? { why: c.note } : {}), added: true, agent: c.agent }); k++; }
  }
  // Added steps go before a goal's check, which reads what they did (it stays last unless it was moved on purpose).
  const last = p.steps.at(-1);
  if ((o.add?.length || o.words?.trim()) && last?.step?.startsWith("g.review.") && out.includes(last)) { out.splice(out.indexOf(last), 1); out.push(last); }
  return out;
}

/** What a line typed in a playbook's change box asks for: start, pause, test, remove / move / change a step by its
 *  number, or a change in words (the default). "change step 3" with nothing after it asks what to change it to. */
export type PlaybookCommand =
  | { kind: "start" } | { kind: "pause" } | { kind: "test" }
  | { kind: "remove"; index: number } | { kind: "move"; index: number; by: -1 | 1 }
  | { kind: "replace"; index: number; words: string }
  | { kind: "ask"; say: string } | { kind: "words" };
export function readCommand(text: string, steps: number): PlaybookCommand {
  const t = text.trim().toLowerCase().replace(/[.!]+$/, "");
  if (/^(please\s+)?(start|turn (it )?on|switch (it )?on|run|launch|go live|kick (it )?off|activate|begin)\b(\s+(it|the playbook|this|now))*$/.test(t)) return { kind: "start" };
  if (/^(please\s+)?(pause|stop|turn (it )?off|switch (it )?off|deactivate|hold)\b(\s+(it|the playbook|this|now))*$/.test(t)) return { kind: "pause" };
  if (/^(test|try)( it| the playbook)?( on 10( people)?)?$/.test(t)) return { kind: "test" };
  const n = t.match(/\bstep\s+(\d+)\b/);
  const i = n ? Number(n[1]) - 1 : -1;
  if (n && (i < 0 || i >= steps)) return { kind: "ask", say: `There's no step ${n[1]}: this playbook has ${steps} steps.` };
  if (n && /^(remove|delete|drop|skip|take out)\b/.test(t)) return { kind: "remove", index: i };
  if (n && /^move\b/.test(t) && /\b(up|earlier|first)\b/.test(t)) return { kind: "move", index: i, by: -1 };
  if (n && /^move\b/.test(t) && /\b(down|later|last)\b/.test(t)) return { kind: "move", index: i, by: 1 };
  if (n && /^(change|replace|edit|swap|make|update)\b/.test(t)) {
    const w = text.trim().match(/\bstep\s+\d+\s*(?:to|into|with|so (?:it|that)|:|-)\s*(.+)$/i)?.[1]?.trim();
    return w && w.length >= 4 ? { kind: "replace", index: i, words: w } : { kind: "ask", say: `What should step ${i + 1} do instead? Say it like: change step ${i + 1} to find personal emails too.` };
  }
  return { kind: "words" };
}
