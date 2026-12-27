// 1:1 programs: the plan the agent fills when someone presses "Start 1:1 program" on an account. Pure code, no AI and
// no I/O, so the demo store (lib/abm.tsx) and the server (pipeline/abm/programs.ts) build the same plan. Week 0
// research, the 1:1 page and the opening email to the champion (so a draft waits in Review as soon as the plan is
// approved), week 1 ads, weeks 1–2 an email per role and LinkedIn connects, weeks 3–4 a high-friction touch and the
// mid-point check, weeks 4–6 case study and invite, week 8 the exit (hand to the deal, drop to tier 2, or stop).
// Every email is a draft the customer's own AI writes and a person approves; everything else is a dated task.

export const PROGRAM_ROLES = ["Champion", "Economic buyer", "Technical", "Legal / procurement", "User"] as const;
export type ProgramRole = (typeof PROGRAM_ROLES)[number];

export type TemplateKey = "tier1" | "expansion" | "stalled" | "event";
export type Channel = "email" | "linkedin" | "ads" | "page" | "gift" | "exec-email" | "video" | "case-study" | "invite" | "call";
export type TouchStatus = "planned" | "drafted" | "task" | "sent" | "done" | "skipped" | "blocked";
export type ExitOutcome = "deal" | "tier2" | "stop";

export const TEMPLATES: { key: TemplateKey; name: string; weeks: number; line: string }[] = [
  { key: "tier1", name: "Tier 1 · 8 weeks", weeks: 8, line: "Research, 1:1 page, ads, an email per role, a high-friction touch, case study, invite" },
  { key: "expansion", name: "Expansion", weeks: 6, line: "A customer's other teams: champion intro, case study from their own team, exec email" },
  { key: "stalled", name: "Stalled deal", weeks: 4, line: "Re-open a quiet deal: new angle per role, exec-to-exec email, business case" },
  { key: "event", name: "Event follow-up", weeks: 3, line: "After an event: notes within a day, LinkedIn connects, invite to a follow-up" },
];

export const CHANNEL_LABEL: Record<Channel, string> = {
  email: "Email", linkedin: "LinkedIn connect", ads: "Ads", page: "1:1 page", gift: "Gift", "exec-email": "Exec email", video: "Video", "case-study": "Case study", invite: "Invite", call: "Call",
};
/** Emails are drafts that go to Review; everything else is a task for the owner. */
export const isDraftChannel = (c: Channel) => c === "email" || c === "case-study" || c === "invite";
export const isHighFriction = (c: Channel) => c === "gift" || c === "exec-email" || c === "video";

export type PlanPerson = { id: string; name: string; role?: string | null; title?: string; replied?: boolean; dnc?: boolean; left?: boolean };
export type PlanAccount = { name: string; industry?: string; employees?: number | null; tier?: number | null; signals?: string[]; hasDeal?: boolean };
export type PlanTouch = { week: number; day: number; channel: Channel; role?: ProgramRole; personId?: string; title: string; brief: string; owner: string };
export type Plan = { goal: string; pain: string; exit: string[]; weeks: number; touches: PlanTouch[] };

const first = (n: string) => n.split(/\s+/)[0] ?? n;

/** The person in a role, if we know one we may contact. */
function inRole(people: PlanPerson[], role: ProgramRole) {
  return people.find((p) => p.role === role && !p.dnc && !p.left && !p.replied);
}

/** The pain hypothesis: from the account's own signals when there are any, else the industry's usual reason. */
function painFor(a: PlanAccount, offer: string): string {
  const sig = (a.signals ?? []).find((s) => /hiring|raised|funding|new |started|pricing|demo/i.test(s));
  const ind = (a.industry || "their").toLowerCase();
  const size = a.employees ? `${a.employees} people` : "a team their size";
  const base = `${a.name} runs ${offer || "this work"} by hand: with ${size} and no one owning it, things slip between teams. ${ind[0]!.toUpperCase()}${ind.slice(1)} teams usually feel it at renewal or audit time.`;
  return sig ? `${base} Why now: ${sig.replace(/\.$/, "")}.` : base;
}

/**
 * Fill the plan from a template. `start` is day 0 (ISO date). Touches are relative (week, day); callers turn them into dates.
 * Roles with nobody in them still get their touch, marked for that role, so the plan shows the gap (and the week-4 check
 * proposes people for it).
 */
export function buildPlan(template: TemplateKey, a: PlanAccount, people: PlanPerson[], owner: string, offer = ""): Plan {
  const t = TEMPLATES.find((x) => x.key === template) ?? TEMPLATES[0]!;
  const touches: PlanTouch[] = [];
  const add = (week: number, day: number, channel: Channel, title: string, brief: string, role?: ProgramRole) => {
    const p = role ? inRole(people, role) : undefined;
    touches.push({ week, day, channel, role, personId: p?.id, title: p ? title.replace("{who}", first(p.name)) : title.replace("{who}", role ? `the ${role.toLowerCase()}` : "them"), brief, owner });
  };
  if (template === "tier1") {
    add(0, 0, "page", `1:1 page for ${a.name}`, `A version of your page for ${a.name}: their name, a same-industry customer, one result.`);
    add(1, 0, "ads", `Add ${a.name} to ads`, "Company-targeted LinkedIn ads to the buying committee's titles.");
    add(0, 0, "email", "Email {who}", "First email to the champion: the pain hypothesis and one customer result.", "Champion");
    add(1, 1, "linkedin", "Connect with {who} on LinkedIn", "A connect with no pitch.", "Champion");
    add(1, 3, "email", "Email {who}", "First email to the economic buyer: the cost of the problem in their words.", "Economic buyer");
    add(2, 0, "linkedin", "Connect with {who} on LinkedIn", "A connect with no pitch.", "Economic buyer");
    add(2, 1, "email", "Email {who}", "To the technical evaluator: how it fits their tools and security.", "Technical");
    add(2, 3, "email", "Follow up with {who}", "Second touch to the champion: a short useful idea, no ask.", "Champion");
    add(3, 1, "gift", "Send {who} a small gift", "Something useful for their team, with a handwritten note. A task for the owner.", "Champion");
    add(3, 3, "exec-email", "Exec email to {who}", "From your founder to theirs: two lines, one question.", "Economic buyer");
    add(4, 1, "email", "Email {who}", "To legal or procurement: how contracts and security reviews usually go.", "Legal / procurement");
    add(4, 3, "case-study", "Case study to {who}", "The closest customer story, with the numbers from your Brain.", "Champion");
    add(5, 2, "email", "Email {who}", "To the people who'd use it day to day: what changes for them.", "User");
    add(6, 1, "invite", "Invite {who} to a 20-minute session", "Invite to a working session on their own contracts.", "Champion");
  } else if (template === "expansion") {
    add(0, 0, "page", `1:1 page for ${a.name}`, "Their team's results so far, for the teams that don't use it yet.");
    add(1, 0, "email", "Ask {who} for an intro", "Ask your champion who else would get the same result.", "Champion");
    add(1, 2, "linkedin", "Connect with {who} on LinkedIn", "A connect with no pitch.", "Economic buyer");
    add(2, 1, "case-study", "Case study to {who}", "Their own team's numbers, written up.", "Economic buyer");
    add(3, 0, "exec-email", "Exec email to {who}", "From your founder: what their first team achieved.", "Economic buyer");
    add(4, 1, "email", "Email {who}", "To the next team's day-to-day users.", "User");
    add(5, 1, "invite", "Invite {who} to a review", "A quarterly review that includes the new team.", "Champion");
  } else if (template === "stalled") {
    add(0, 1, "email", "Email {who}", "A new angle on the deal: what changed since you last spoke.", "Champion");
    add(1, 0, "exec-email", "Exec email to {who}", "Exec-to-exec: is this still a priority this quarter?", "Economic buyer");
    add(1, 2, "case-study", "Business case for {who}", "The cost of waiting, with a customer result.", "Economic buyer");
    add(2, 1, "video", "Record a short video for {who}", "Two minutes, their own use case. A task for the owner.", "Champion");
    add(3, 0, "call", "Call {who}", "Ask straight: keep going, pause, or close it out.", "Champion");
  } else {
    add(0, 1, "email", "Notes to {who} from the event", "Within a day: what you talked about and one useful link.", "Champion");
    add(0, 1, "linkedin", "Connect with {who} on LinkedIn", "Mention the event.", "Champion");
    add(0, 2, "linkedin", "Connect with {who} on LinkedIn", "Mention the event.", "Economic buyer");
    add(1, 1, "case-study", "Case study to {who}", "The customer story closest to what they asked about.", "Champion");
    add(2, 1, "invite", "Invite {who} to a follow-up", "A 20-minute follow-up on their own setup.", "Champion");
  }
  const goal = template === "expansion" ? `A second team at ${a.name} live in ${t.weeks} weeks`
    : template === "stalled" ? `A yes, a no or a date from ${a.name} in ${t.weeks} weeks`
    : template === "event" ? `A follow-up meeting with ${a.name} in ${t.weeks} weeks`
    : `A first meeting with ${a.name}'s buying committee in ${t.weeks} weeks`;
  const exit = template === "stalled"
    ? ["A date for the decision · keep the deal going", "No answer by week 4 · close it out", "They reply · every touch stops for them"]
    : [`A meeting or open deal · hand to the deal`, `Engaged but no meeting by week ${t.weeks} · drop to tier 2`, `No engagement by week ${t.weeks} · stop`, "Anyone replies · every touch stops for them"];
  return { goal, pain: painFor(a, offer), exit, weeks: t.weeks, touches: touches.sort((x, y) => x.week * 7 + x.day - (y.week * 7 + y.day)) };
}

const DAY = 864e5;
/** A touch's date from the program's start (week 0, day 0). */
export const touchDate = (start: string | number, week: number, day: number) => new Date(new Date(start).getTime() + (week * 7 + day) * DAY).toISOString();
/** Which week the program is in (0-based), and its label: "1:1 · week 3 of 8". */
export function programWeek(start: string | number, now = Date.now()): number { return Math.max(0, Math.floor((now - new Date(start).getTime()) / (7 * DAY))); }
export function programChip(p: { template: TemplateKey; state: string; startAt: string; weeks: number }, now = Date.now()): string {
  if (p.state === "draft") return "1:1 · plan to approve";
  if (p.state === "ended") return "1:1 · ended";
  if (p.state === "paused") return "1:1 · paused";
  return `1:1 · week ${Math.min(p.weeks, programWeek(p.startAt, now) + 1)} of ${p.weeks}`;
}

/** Week-4 check: under half the committee engaged → propose people for the empty or quiet roles. */
export function coverageCheck(people: PlanPerson[], engagedIds: Set<string>) {
  const total = PROGRAM_ROLES.length;
  const engaged = PROGRAM_ROLES.filter((r) => people.some((p) => p.role === r && engagedIds.has(p.id))).length;
  const missing = PROGRAM_ROLES.filter((r) => !people.some((p) => p.role === r && !p.left && !p.dnc));
  const quiet = PROGRAM_ROLES.filter((r) => people.some((p) => p.role === r) && !people.some((p) => p.role === r && engagedIds.has(p.id)));
  return { engaged, total, pct: Math.round((engaged / total) * 100), low: engaged / total < 0.5, missing, quiet };
}

/** Week-8 exit, proposed by the agent: a meeting or deal → hand to the deal; engaged → tier 2; quiet → stop. */
export function proposeExit(o: { hasDeal: boolean; replied: boolean; stage: string }): { outcome: ExitOutcome; why: string } {
  if (o.hasDeal || o.stage === "opportunity") return { outcome: "deal", why: "There's an open deal · hand it to the deal owner" };
  if (o.replied || o.stage === "engaged") return { outcome: "tier2", why: "Engaged but no meeting yet · keep them warm in tier 2" };
  return { outcome: "stop", why: "No engagement in the program · stop and free the slot" };
}
export const EXIT_LABEL: Record<ExitOutcome, string> = { deal: "Hand to the deal", tier2: "Drop to tier 2", stop: "Stop" };
