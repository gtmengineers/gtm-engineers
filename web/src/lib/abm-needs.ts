// What waits for a person in a company's ABM, and what's running (one definition): the live ABM chat's opening and Work
// (components/agent-abm/live-abm.tsx), ABM's header count and its sidebar row (pipeline/views: abm.home, frame.agents).
import { isStuck, type AbmFlow } from "./abm-flow";

export type AbmNeed = { id: string; title: string; button: string; open: string };
const n = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;

export function abmNeeds(s: AbmFlow): AbmNeed[] {
  const out: AbmNeed[] = [];
  const hand = s.accounts.filter((a) => a.handoff && !a.handoff.accepted && !a.handoff.notNow).length;
  if (hand) out.push({ id: "handoff", title: `${n(hand, "hand-off")} waiting`, button: "Open hand-offs", open: "handoff" });
  const drafts = (s.asks ?? []).filter((k) => k.status === "waiting").length;
  if (drafts) out.push({ id: "emails", title: `${n(drafts, "draft")} to review`, button: "Review drafts", open: "emails" });
  // Gifts & mail are not in the new version: waiting mail is never a need here.
  const ads = s.creatives.filter((c) => c.status === "waiting").length;
  if (ads) out.push({ id: "ads", title: `${n(ads, "ad")} to approve`, button: "Review ads", open: "ads" });
  if (s.accounts.length && !s.plan.signed.marketing) out.push({ id: "plan", title: "The plan isn't signed", button: "Open the plan", open: "plan" });
  const stuck = s.accounts.filter(isStuck).length;
  if (stuck) out.push({ id: "monday", title: `${n(stuck, "account")} stuck`, button: "Open Monday review", open: "monday" });
  if (!s.accounts.length) out.push({ id: "accounts", title: "No target accounts yet", button: "Add accounts", open: "candidates" });
  return out;
}

export function abmRunning(s: AbmFlow): string[] {
  const people = s.accounts.filter((a) => a.peopleAsked).length, checks = s.accounts.filter((a) => a.checkAsked).length;
  const writing = (s.asks ?? []).filter((k) => k.status === "writing").length;
  return [s.sync?.fitsAsked ? "Finding companies that fit your ICPs" : "", people ? `Finding people at ${n(people, "account")}` : "", checks ? `Research on ${n(checks, "account")}` : "", writing ? `${n(writing, "draft")} being written by your AI` : ""].filter(Boolean);
}

/** ABM's row and header: set up or not, how many things need a person, how many are running, the first line. */
export function abmRow(s: AbmFlow | null): { needs: number; running: number; line: string } {
  if (!s || !s.setup.done) return { needs: 0, running: 0, line: s && s.setup.step > 1 ? "Finish setting up ABM" : "Set up ABM" };
  const needs = abmNeeds(s), running = abmRunning(s);
  return { needs: needs.length, running: running.length, line: needs[0]?.title ?? running[0] ?? `${n(s.accounts.length, "account")} · up to date` };
}
