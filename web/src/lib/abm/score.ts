// Score with decay, stage from the score, trend, the top signal, buying-committee coverage, and what moved this week.
import { DAY, ROLES } from "../abm-kit";
import { scoreCache } from "./state";
import { daysAgo, now, reachable, targets } from "./helpers";
import type { AbmState, Account, Role, Signal, Stage, WeightKey } from "./types";
import { STAGES } from "./types";

// ---- score and stage -------------------------------------------------------------------------------------------------
/** Signal weight by age: full for a week, 0.75× to 30 days, half to 89, gone at 90. */
export function decay(days: number): number { return days < 0 ? 0 : days <= 7 ? 1 : days <= 30 ? 0.75 : days < 90 ? 0.5 : 0; }
export const decayLabel = (days: number) => (days <= 7 ? "Full" : days <= 30 ? "0.75×" : days < 90 ? "0.5×" : "Gone");
export function points(s: Signal, w: Record<WeightKey, number>): number {
  return s.kind === "visit" ? (s.high ? w.highIntent : w.visit) : w[s.kind];
}
export function scoreAt(p: AbmState, accountId: string, t = now()): number {
  const day = Math.floor(t / DAY); const k = `${accountId}:${day}`;
  const hit = scoreCache.get(k); if (hit !== undefined) return hit;
  let sum = 0;
  for (const s of p.signals) if (s.accountId === accountId) { const at = new Date(s.at).getTime(); if (at <= t) sum += points(s, p.settings.weights) * decay((t - at) / DAY); }
  const v = Math.min(100, Math.round(sum)); scoreCache.set(k, v); return v;
}
/** Four stages: an open deal is an Opportunity; over the threshold is Engaged; any signal in 90 days is Aware. */
export function stageAt(p: AbmState, a: Account, t = now()): Stage {
  if (a.openDeal && new Date(a.openDeal.since).getTime() <= t) return "opportunity";
  if (scoreAt(p, a.id, t) >= p.settings.threshold) return "engaged";
  if (p.signals.some((s) => s.accountId === a.id && new Date(s.at).getTime() <= t && t - new Date(s.at).getTime() < 90 * DAY)) return "aware";
  return "unknown";
}
export function daysInStage(p: AbmState, a: Account): number {
  const st = stageAt(p, a); let d = 1;
  while (d < 120 && stageAt(p, a, now() - d * DAY) === st) d++;
  return d - 1;
}
/** Daily scores for the last 14 days (oldest first) and the change over 7 days. */
export function trend(p: AbmState, a: Account): { line: number[]; delta: number } {
  const line = Array.from({ length: 14 }, (_, i) => scoreAt(p, a.id, now() - (13 - i) * DAY));
  return { line, delta: line[13]! - line[6]! };
}
export function topSignal(p: AbmState, a: Account): Signal | undefined {
  const w = p.settings.weights;
  return p.signals.filter((s) => s.accountId === a.id && daysAgo(s.at) < 30).sort((x, y) => points(y, w) * decay(daysAgo(y.at)) - points(x, w) * decay(daysAgo(x.at)))[0];
}
/** Buying committee coverage: roles with a person we can still reach, of five. */
export function committee(p: AbmState, a: Account): { filled: Role[]; missing: Role[] } {
  const roles = new Set(reachable(p, a.id).filter((x) => x.role).map((x) => x.role!));
  return { filled: ROLES.filter((r) => roles.has(r)), missing: ROLES.filter((r) => !roles.has(r)) };
}
/** Monday's "what moved": target accounts whose stage changed this week, or whose score rose 15+. */
export type Move = { a: Account; from: Stage; to: Stage; delta: number; why: Signal[] };
export function moved(p: AbmState): Move[] {
  return targets(p).map((a) => {
    const from = stageAt(p, a, now() - 7 * DAY); const to = stageAt(p, a); const delta = trend(p, a).delta;
    const why = p.signals.filter((s) => s.accountId === a.id && daysAgo(s.at) <= 7).slice(0, 2);
    return { a, from, to, delta, why };
  }).filter((m) => (STAGES.indexOf(m.to) > STAGES.indexOf(m.from)) || m.delta >= 15).sort((x, y) => STAGES.indexOf(y.to) - STAGES.indexOf(x.to) || y.delta - x.delta);
}
