// The ABM stage engine, made to be read and corrected. Three inputs kept apart: fit (the plan), engagement (points per
// signal × who counts × how much still counts, capped per kind per week, 0–100) and breadth (people and buying roles
// engaged). Gates say when an account moves on; back rules say when it slips. Everything a screen shows ("why here",
// "to move on", "could slip", a preview of a rule change) comes from these functions. Pure.
import { DAY, STAGES, daysInStage, type Account, type AbmFlow, type Role, type SourceKey, type Stage } from "./abm-flow";

export type SignalKind = "demo" | "pricing" | "strong" | "content" | "ad" | "seen" | "hiring" | "found" | "other";
export const KIND_LABEL: Record<SignalKind, string> = { demo: "Demo request or reply", pricing: "Pricing or demo page", strong: "Integrations or security page", content: "Report download or webinar", ad: "Ad click", seen: "Saw an ad (adds nothing)", hiring: "Hiring for the role", found: "Research finding (adds nothing)", other: "Blog or other page" };
/** What started a signal play: engaged with a post, building a new team, G2 buyer intent, on an event list. */
export type SignalTag = "engaged_post" | "new_team" | "g2" | "event";
export const TAG_LABEL: Record<SignalTag, string> = { engaged_post: "Engaged with a post", new_team: "Building a new team", g2: "G2 buyer intent", event: "On an event list" };
export type Signal = {
  id: string; at: string; kind: SignalKind; what: string; source: SourceKey;
  personId?: string; who: string; role?: Role | "none" | "anonymous";
  match?: number; confirmed?: boolean; ignored?: { by: string; why: string };
  /** signal plays: which kind of signal, its link (the post, the job, the list), and the event's date */
  tag?: SignalTag; url?: string; eventAt?: string;
};
export type Rules = {
  version: number; points: Record<SignalKind, number>; role: number; noRole: number; anonymous: number;
  fullDays: number; halfDays: number; goneDays: number; weeklyCap: number; matchMin: number;
  awareScore: number; interestedScore: number; interestedPeople: number;
  salesScore: number; salesPricing: number; salesRoles: number;
  backScore: number; backDays: number; stuckDays: number;
  signed?: { by: string; at: string }[]; note?: string;
};
export const DEFAULT_RULES: Rules = {
  version: 3, points: { demo: 40, pricing: 20, strong: 12, content: 15, ad: 8, seen: 0, hiring: 10, found: 0, other: 3 }, role: 1.5, noRole: 1, anonymous: 0.5,
  fullDays: 7, halfDays: 30, goneDays: 90, weeklyCap: 40, matchMin: 0.7,
  awareScore: 1, interestedScore: 25, interestedPeople: 2, salesScore: 50, salesPricing: 2, salesRoles: 2,
  backScore: 15, backDays: 21, stuckDays: 30,
};

const age = (iso: string) => Math.max(0, (Date.now() - new Date(iso).getTime()) / DAY);
/** How much a signal still counts: full for `fullDays`, half at `halfDays`, nothing after `goneDays` (straight lines between). */
export function stillCounts(r: Rules, iso: string): number {
  const d = age(iso);
  if (d <= r.fullDays) return 1;
  if (d <= r.halfDays) return 1 - 0.5 * ((d - r.fullDays) / (r.halfDays - r.fullDays));
  if (d <= r.goneDays) return 0.5 * (1 - (d - r.halfDays) / (r.goneDays - r.halfDays));
  return 0;
}
const who = (r: Rules, s: Signal) => (s.role === "anonymous" ? r.anonymous : s.role === "none" || !s.role ? (s.personId ? r.noRole : r.noRole) : r.role);
export const counted = (r: Rules, s: Signal) => !s.ignored && (s.match === undefined || s.match >= r.matchMin || s.confirmed);

export type Line = { s: Signal; base: number; mult: number; still: number; adds: number; capped: boolean; note?: string };
/** Every signal with what it adds, newest first; the weekly cap applies per kind per calendar week (oldest first). */
export function lines(r: Rules, a: Account): Line[] {
  const sig = [...(a.signals ?? [])].sort((x, y) => (x.at < y.at ? -1 : 1));
  const used = new Map<string, number>();
  const out = sig.map((s): Line => {
    const base = r.points[s.kind] ?? 0; const mult = who(r, s); const still = stillCounts(r, s.at);
    if (!counted(r, s)) return { s, base, mult, still, adds: 0, capped: false, note: s.ignored ? `Ignored by ${s.ignored.by}: “${s.ignored.why}”` : `Unsure it’s ${a.name} (${Math.round((s.match ?? 0) * 100)}%)` };
    const wk = `${s.kind}:${Math.floor(age(s.at) / 7)}`;
    const raw = base * mult; const before = used.get(wk) ?? 0; const room = Math.max(0, r.weeklyCap - before);
    const take = Math.min(raw, room); used.set(wk, before + take);
    return { s, base, mult, still, adds: Math.round(take * still), capped: take < raw, note: take < raw ? "This kind of signal reached its weekly limit" : undefined };
  });
  return out.reverse();
}
export const score = (r: Rules, a: Account) => Math.min(100, lines(r, a).reduce((n, l) => n + l.adds, 0));
export const scoreWord = (n: number) => (n >= 75 ? "very high" : n >= 50 ? "high" : n >= 25 ? "medium" : n > 0 ? "low" : "none yet");
const recent = (r: Rules, a: Account, days = 30) => (a.signals ?? []).filter((s) => counted(r, s) && age(s.at) <= days);
export const peopleEngaged = (r: Rules, a: Account) => new Set(recent(r, a).map((s) => s.personId ?? (s.role === "anonymous" ? `anon:${s.id}` : undefined)).filter(Boolean)).size;
export const rolesEngaged = (r: Rules, a: Account) => new Set(recent(r, a).filter((s) => s.role && s.role !== "none" && s.role !== "anonymous").map((s) => s.role)).size;
const knownPricing = (r: Rules, a: Account) => { const m = new Map<string, number>(); for (const s of recent(r, a)) if (s.kind === "pricing" && s.personId) m.set(s.who, (m.get(s.who) ?? 0) + 1); return [...m.entries()].sort((x, y) => y[1] - x[1])[0]; };
const strongAction = (r: Rules, a: Account) => recent(r, a).find((s) => s.kind === "pricing" || s.kind === "demo" || s.kind === "strong" || s.kind === "content");
const buyingSignal = (r: Rules, a: Account) => recent(r, a).find((s) => s.kind === "demo");

export type Cond = { state: "ok" | "half" | "no"; text: string; note?: string };
/** The conditions that put the account in its stage. */
export function whyHere(r: Rules, a: Account): Cond[] {
  const sc = score(r, a); const last = a.history[a.history.length - 1];
  if (a.stage === "target") return [{ state: "ok", text: "On the list, agreed with sales", note: "no signal yet" }];
  if (a.stage === "opportunity" || a.stage === "won") return [{ state: "ok", text: a.stage === "won" ? "Closed won in HubSpot" : "A deal is open in HubSpot", note: last?.why }];
  if (last?.by && last.by !== "Agent" && last.by !== "HubSpot" && last.by !== "Engine") return [{ state: "ok", text: `Moved by hand by ${last.by}`, note: last.why }];
  if (a.stage === "sales") { const b = buyingSignal(r, a); return [{ state: "ok", text: b ? `${b.who} ${b.what.toLowerCase()}` : last?.why ?? "Buying signal", note: "a buying signal moves it straight away" }]; }
  const st = strongAction(r, a);
  const out: Cond[] = [{ state: sc > 0 ? "ok" : "no", text: `Engagement is ${scoreWord(sc)}`, note: `score ${sc}` }];
  if (a.stage === "interested") { const p = peopleEngaged(r, a); out.unshift(st ? { state: "ok", text: `${st.who} ${st.what.toLowerCase()}`, note: ago(st.at) } : { state: "half", text: "No strong action" }); out.push({ state: p >= r.interestedPeople ? "ok" : "half", text: `${p} ${p === 1 ? "person" : "people"} engaged this month` }); }
  return out;
}
/** What the next stage needs, condition by condition (one route or the other where there are two). */
export function toMoveOn(r: Rules, a: Account): { next?: Stage; any?: Cond[]; all?: Cond[]; only?: Cond[] } {
  const sc = score(r, a);
  switch (a.stage) {
    case "target": return { next: "aware", only: [{ state: "no", text: "Any engagement: an ad click, a visit or content", note: "the Target play is on it" }] };
    case "aware": { const p = peopleEngaged(r, a); const st = strongAction(r, a);
      return { next: "interested", all: [{ state: sc >= r.interestedScore ? "ok" : sc >= r.interestedScore / 2 ? "half" : "no", text: "Medium engagement", note: `${sc} of ${r.interestedScore}` },
        { state: p >= r.interestedPeople || st ? "ok" : p ? "half" : "no", text: `${r.interestedPeople} people engaged, or one strong action`, note: st ? `${st.who}: ${st.what.toLowerCase()}` : `${p} so far` }] }; }
    case "interested": { const kp = knownPricing(r, a); const ro = rolesEngaged(r, a);
      return { next: "sales", any: [{ state: buyingSignal(r, a) ? "ok" : "no", text: "A demo request or a reply to the rep", note: "moves it straight away" }],
        all: [{ state: sc >= r.salesScore ? "ok" : "no", text: "High engagement", note: sc >= r.salesScore ? "done" : `${sc} of ${r.salesScore}` },
          { state: kp && kp[1] >= r.salesPricing ? "ok" : kp ? "half" : "no", text: `A known person on pricing ${r.salesPricing === 1 ? "once" : `${r.salesPricing} times`}`, note: kp ? `${kp[0]}: ${kp[1] === 1 ? "once" : `${kp[1]} times`} so far` : "nobody yet" },
          { state: ro >= r.salesRoles ? "ok" : ro ? "half" : "no", text: `${r.salesRoles} buying roles engaging`, note: `${ro} so far` }] }; }
    case "sales": return { next: "opportunity", only: [{ state: "no", text: "A deal opened in HubSpot", note: "Opportunity only ever comes from HubSpot" }] };
    case "opportunity": return { next: "won", only: [{ state: "no", text: "Closed won in HubSpot" }] };
    default: return {};
  }
}
/** Days until the account would move back a stage if nothing happens (undefined when it can't slip). */
export function couldSlipIn(r: Rules, a: Account): number | undefined {
  if (a.stage !== "interested" && a.stage !== "aware") return undefined;
  for (let d = 0; d <= 120; d++) {
    const shifted = { ...a, signals: (a.signals ?? []).map((s) => ({ ...s, at: new Date(new Date(s.at).getTime() - d * DAY).toISOString() })) };
    if (score(r, shifted) < r.backScore) return d + r.backDays;
  }
  return undefined;
}
export const isStuckE = (r: Rules, a: Account) => (a.stage === "aware" || a.stage === "interested") && daysInStage(a) >= r.stuckDays;
/** Where the engine would put the account today (CRM stages and hand-set ones stay where they are). */
export function evaluate(r: Rules, a: Account): Stage {
  if (a.stage === "opportunity" || a.stage === "won") return a.stage;
  if (a.lockUntil && a.lockUntil > new Date().toISOString()) return a.stage;
  const sc = score(r, a); const kp = knownPricing(r, a);
  if (buyingSignal(r, a) || (sc >= r.salesScore && kp && kp[1] >= r.salesPricing && rolesEngaged(r, a) >= r.salesRoles)) return a.stage === "sales" ? "sales" : STAGES.indexOf(a.stage) < 3 ? "sales" : a.stage;
  if (a.stage === "sales") return "sales";
  if (sc >= r.interestedScore && (peopleEngaged(r, a) >= r.interestedPeople || strongAction(r, a))) return "interested";
  if (sc >= r.awareScore) return a.stage === "interested" && sc >= r.backScore ? "interested" : "aware";
  return a.stage === "target" ? "target" : a.stage;
}
/** A rule change, before it applies: every account that would move, and where to. */
export function preview(current: Rules, draft: Rules, flow: AbmFlow) {
  return flow.accounts.map((a) => ({ a, from: a.stage, to: evaluate(draft, a) })).filter((x) => x.to !== x.from && evaluate(current, x.a) !== x.to);
}
/** The same rule change tried on last quarter's deals (demo: a fixed sample of 6 deals and 8 that didn't become one). */
export function backtest(r: Rules) {
  const easier = (r.salesScore < 50 ? 1 : 0) + (r.salesPricing < 2 ? 1 : 0) + (r.salesRoles < 2 ? 1 : 0);
  return { caught: Math.min(6, 4 + Math.min(easier, 2)), of: 6, earlier: 5 + easier * 2, falseAlarms: 2 + Math.max(0, easier - 1) };
}
/** Close to moving on: one condition left. */
export function closeToMoving(r: Rules, a: Account): boolean {
  const m = toMoveOn(r, a); if (!m.all) return false;
  const left = m.all.filter((c) => c.state !== "ok").length;
  return left === 1 && m.all.some((c) => c.state === "half");
}
const ago = (iso: string) => { const d = Math.floor(age(iso)); return d === 0 ? "today" : d === 1 ? "yesterday" : `${d} days ago`; };

// ---- demo signals, consistent with each account's stage and history ----
const at = (d: number) => new Date(Date.now() - d * DAY).toISOString();
let n = 0; const sid = () => `s${++n}`;
export function demoSignals(a: Account): Signal[] {
  const p = (role: Role) => a.people.find((x) => x.role === role);
  const champ = p("Champion"); const eb = p("Economic buyer");
  // LinkedIn reports ad results per company, never per person (LinkedIn's Restricted Uses): ad signals belong to the
  // company, whoever the demo would have named.
  const S = (d: number, kind: SignalKind, what: string, source: SourceKey, person?: { id: string; name: string; role?: Role }, extra: Partial<Signal> = {}): Signal =>
    kind === "ad" ? { id: sid(), at: at(d), kind, what, source: "ads", who: `${a.name} · by company`, role: "none", ...extra }
    : ({ id: sid(), at: at(d), kind, what, source, personId: person?.id, who: person?.name ?? `Someone at ${a.name}`, role: person ? person.role ?? "none" : "anonymous", ...extra });
  if (a.id === "meadowstudio") return [
    S(1, "demo", "Requested a demo", "web", eb), S(2, "pricing", "Visited /pricing", "web", eb), S(2, "hiring", "Hiring a contracts manager", "jobs", undefined, { who: a.name, role: "none" }),
    S(4, "strong", "Visited /security", "web"), S(8, "ad", "Clicked the case study ad", "li", champ), S(13, "pricing", "Visited /pricing", "web", champ), S(26, "ad", "Clicked an ad", "li", champ)];
  if (a.id === "glowlabs") { const priya = a.people.find((x) => x.role === "Champion");
    return [S(2, "pricing", "Visited /pricing", "web", priya), S(2, "pricing", "Visited /pricing", "web"), S(3, "pricing", "Visited /pricing", "web", { id: "gl-tom", name: "Tom W." }),
      S(9, "ad", "Clicked the case study ad", "li", priya), S(12, "hiring", "Hiring an ops lead", "jobs", undefined, { who: a.name, role: "none" }), S(20, "other", "Read the blog", "web"),
      S(40, "content", "Watched the webinar replay", "media", { id: "gl-maya", name: "Maya K." }), S(25, "pricing", "Visited /pricing", "web", undefined, { match: 0.54, who: "A visitor, 54% sure" }),
      S(3, "strong", "Visited /security", "web", undefined, { who: "Visitor from a partner agency", ignored: { by: "Ana R.", why: "our partner" } })]; }
  const d0 = daysInStage(a);
  switch (a.stage) {
    case "target": return [];
    case "aware": return [S(d0, "ad", "Clicked an ad", "li", champ)];
    case "interested": return [S(d0 + 3, "ad", "Clicked an ad", "li", champ), S(d0, "pricing", "Visited /pricing", "web", champ), S(d0, "content", "Downloaded the renewal report", "web", eb ?? undefined)];
    case "sales": return [S(d0 + 6, "pricing", "Visited /pricing", "web", champ), S(d0, "demo", "Asked for a meeting", "web", eb ?? champ)];
    default: return [S(d0 + 10, "demo", "Requested a demo", "web", eb ?? champ)];
  }
}

/** Hot this week: engagement in the last 7 days against the usual week (the 4 weeks before). Hot when this week is
 * at least 30 points and at least twice the usual. Raw points × who, no fade, ignored ones left out.
 */
export function heat(r: Rules, a: Account): { now: number; usual: number; hot: boolean; times: number; people: number } {
  const pts = (s: Signal) => (counted(r, s) ? (r.points[s.kind] ?? 0) * who(r, s) : 0);
  const sig = a.signals ?? [];
  const now = Math.round(sig.filter((s) => age(s.at) <= 7).reduce((n, s) => n + pts(s), 0));
  const usual = Math.round(sig.filter((s) => age(s.at) > 7 && age(s.at) <= 35).reduce((n, s) => n + pts(s), 0) / 4);
  const people = new Set(sig.filter((s) => age(s.at) <= 7 && counted(r, s)).map((s) => s.personId ?? s.who)).size;
  const times = usual ? Math.round(now / usual) : now ? 99 : 0;
  return { now, usual, hot: now >= 30 && now >= 2 * Math.max(usual, 5), times, people };
}
export const heatWord = (h: ReturnType<typeof heat>) => `${h.people} ${h.people === 1 ? "person" : "people"} this week · ${h.times >= 99 || !h.usual ? "nothing the weeks before" : `${h.times}× a usual week`}`;
