// The guardrails every play and program touch goes through, and the checks on a draft (real proof, length, subject).
import { helpers } from "../store";
import { isLive } from "../mode";
import { PLACEHOLDER } from "../search-kit";
import { demoProofItems } from "../demo-lazy";
import { isDraftChannel } from "../abm-program";
import { daysAgo } from "./helpers";
import type { AbmState, Account, Draft, Person, Touch } from "./types";

// ---- guardrails ------------------------------------------------------------------------------------------------------
const weekTouches = (p: AbmState, accountId: string) => p.drafts.filter((d) => d.accountId === accountId && daysAgo(d.createdAt) < 7 && d.state !== "skipped").length + p.tasks.filter((t) => t.accountId === accountId && daysAgo(t.createdAt) < 7 && t.kind !== "page" && t.kind !== "ads").length;
/** Why a play can't touch this person now, or null. The same rule for every play and for a person's own "Draft email". */
export function blockedWhy(p: AbmState, a: Account, person: Person | undefined, playId?: string): string | null {
  const g = p.settings.guard;
  if (g.customers && a.source === "customer") return "Customer";
  if (g.competitors && a.source === "competitor") return "Competitor";
  if (g.openDeals && a.openDeal && playId) return `Open deal: ${a.owner} works it`;
  if (person?.dnc) return `${person.name} is on do not contact`;
  if (person?.left) return `${person.name} left the company`;
  if (person?.replied) return `${person.name} replied: stopped`;
  if (person && p.drafts.some((d) => d.personId === person.id && ["writing", "waiting_claude", "review"].includes(d.state))) return `${person.name} already has a draft waiting`;
  if (person && playId) {
    const last = p.runs.find((r) => r.playId === playId && r.personId === person.id && (r.status === "drafted" || r.status === "sent" || r.status === "task"));
    if (last && daysAgo(last.at) < p.settings.reentryDays) return `${person.name} was in this play ${daysAgo(last.at)} d ago · back in after ${p.settings.reentryDays} days`;
  }
  if (playId && weekTouches(p, a.id) >= p.settings.weeklyCap) return `Weekly cap reached (${p.settings.weeklyCap} touches this week)`;
  return null;
}
/** A 1:1 program's own rule: exclusions, stop on reply, do not contact, left, the weekly cap. Open deals are allowed (the
 *  stalled-deal template is for them). Returns [why, wait]: wait = try again later rather than skip. */
export function touchBlocked(p: AbmState, a: Account, person: Person | undefined, t: Touch): [string, boolean] | null {
  const g = p.settings.guard;
  if (g.customers && a.source === "customer" && t.channel !== "page") return ["Customer", false];
  if (g.competitors && a.source === "competitor") return ["Competitor", false];
  const needsPerson = t.channel !== "page" && t.channel !== "ads";
  if (needsPerson && !person) return [`No one in the ${t.role === "Legal / procurement" ? "procurement" : t.role?.toLowerCase() ?? ""} role yet · find a person`, false];
  if (person?.dnc) return [`${person.name} is on do not contact`, false];
  if (person?.left) return [`${person.name} left the company`, false];
  if (person?.replied) return [`${person.name} replied · touches stopped for them`, false];
  if (person && isDraftChannel(t.channel) && p.drafts.some((d) => d.personId === person.id && ["writing", "waiting_claude", "review"].includes(d.state))) return ["Waits for the earlier draft to them", true];
  if (needsPerson && weekTouches(p, a.id) >= p.settings.weeklyCap) return [`Weekly cap (${p.settings.weeklyCap}) · goes out next week`, true];
  return null;
}

/** A real customer result from the Brain's proof, or the placeholder. Never made up. */
export function proofLine(): string {
  // Demo only: a fresh demo workspace's Brain can be empty, so fall back to Fernway's demo proof (lib/demo.ts) and the
  // click-through can approve. Live keeps the rule: no proof in their Brain → the placeholder, Approve off.
  const own = helpers.state().proof;
  const proof = own.length || isLive() ? own : demoProofItems(["demo", "demo", "demo"]);
  return proof.find((x) => x.type === "case study")?.fact ?? proof.find((x) => x.type === "number")?.fact ?? PLACEHOLDER;
}
export const fill = (t: string) => t.replace("{proof}", proofLine());
export const words = (t: string) => t.trim().split(/\s+/).filter(Boolean).length;
export const MAX_WORDS = 120;
export function draftChecks(d: Draft): string[] {
  const out: string[] = [];
  if (fill(d.body).includes(PLACEHOLDER)) out.push("Needs a real customer result · add one in Brain");
  const n = words(fill(d.body)); if (n > MAX_WORDS) out.push(`${n} words · keep it under ${MAX_WORDS}`);
  if (!d.subject.trim()) out.push("Add a subject");
  return out;
}
