// What the actions and the tick share: Search's store (context, competitors, their Claude, Manual/Autopilot), small
// helpers, and the checks every draft gets before review.
import { helpers } from "../store";
import { isLive } from "../mode";
import { IDEAS } from "../demo-lazy";
import { liveIdeas } from "../gtm-kit";
import { uid } from "../uid";
import { now } from "./state";
import type { Flag, Gtm, Issue, Post } from "./types";

export const claudeOn = () => helpers.state().connections.claude;
/** Post ideas: the demo list, or in live the things they sell. */
export const ideaPool = () => (isLive() ? liveIdeas(helpers.state().context?.offerings ?? []) : IDEAS);
/** Live: connecting a tool happens on Connections (their real account), never with a demo tick. */
export const toConnections = (key: string) => { if (typeof window !== "undefined") window.location.assign(`/connections#${key}`); };
// Manual (default) or Autopilot: one switch for the workspace, set on the Board or an agent's Overview.
export const autopilot = () => helpers.state().mode === "auto";
export const competitorNames = () => helpers.state().competitors.filter((c) => c.on).map((c) => c.domain.replace(/\..*$/, "").toLowerCase());
export const toast = (g: Gtm, text: string, href?: string) => { g.toast = { text, href, at: now() }; };
export const find = <T extends { id: string }>(xs: T[], id: string) => xs.find((x) => x.id === id)!;

// ---- checks (labels before review) --------------------------------------------------------------------------------
/** The number is in the company's own proof. */
const proven = (n: string) => (helpers.state().proof ?? []).some((x) => x.fact.includes(n));
export function postFlags(p: Post): Flag[] {
  const out: Flag[] = [];
  const named = competitorNames().find((c) => c.length > 2 && p.text.toLowerCase().includes(c));
  if (named) out.push({ id: uid(), level: "red", text: `Names a competitor (${named})`, fix: "Needs your yes, or remove it" });
  const unproven = p.text.match(/\b\d{2,3}%/);
  if (unproven && !proven(unproven[0])) out.push({ id: uid(), level: "red", text: `"${unproven[0]}" has no source in your proof`, fix: "Remove the number, or add the proof" });
  if (p.text.split("\n")[0]!.length > 140) out.push({ id: uid(), level: "amber", text: "The hook runs past LinkedIn's 'see more' cut", fix: "Shorten line 1" });
  if (!isLive() && /31 contracts|400 contracts/.test(p.text)) out.push({ id: uid(), level: "amber", text: "A customer number: is it OK to share?", fix: "Mark it OK, or ask Claude to keep it vague" });
  return out;
}
export function issueFlags(i: Issue): Flag[] {
  const out: Flag[] = [];
  const all = i.blocks.map((b) => b.text).join(" ").toLowerCase();
  const named = competitorNames().find((c) => c.length > 2 && all.includes(c));
  if (named) out.push({ id: uid(), level: "red", text: `Names a competitor (${named})`, fix: "Needs your yes, or remove it" });
  if (!isLive() && /7%/.test(all)) out.push({ id: uid(), level: "red", text: '"7%" price rise has no source in your proof', fix: "Remove the number, or add the proof" });
  if (i.subject.length > 50) out.push({ id: uid(), level: "amber", text: `Subject is ${i.subject.length} characters (aim for 30–50)`, fix: "Pick a shorter one" });
  return out;
}
/** The same checks, whatever their ids. */
export const sameFlags = (a: Flag[], b: Flag[]) => a.length === b.length && b.every((f) => a.some((x) => x.text === f.text));
export const keepDone = (old: Flag[], fresh: Flag[]) => fresh.map((f) => old.find((o) => o.text === f.text && o.done) ?? f);
