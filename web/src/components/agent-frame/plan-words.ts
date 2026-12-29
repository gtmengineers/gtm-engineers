// The short lines the plan card, Work and the Claude plan-limit card share, so two places never say it differently
// (checked by scripts/checks/plan-words.check.ts).
import type { ChiefAsk, GoalPlan, GoalPlanStep } from "@/contracts/frame";
import { fmtClock } from "@/lib/dates";
import { t, tx } from "@/lib/i18n";

/** Where a plan is. A plan waits at a step that stopped, so it isn't "Running" then. */
export function planState(p: Pick<GoalPlan, "state" | "steps">): string {
  if (p.state === "draft") return t("Plan · waiting for your yes");
  if (p.state === "paused") return t("Paused");
  if (p.state === "done") return t("Done");
  if (p.state !== "running") return t("Stopped");
  const n = { done: String(p.steps.filter((s) => s.state === "done").length), all: String(p.steps.length) };
  const going = p.steps.some((s) => s.state === "running" || s.state === "waiting");
  const stopped = going ? undefined : p.steps.find((s) => s.state === "failed");
  if (stopped) return t("Stopped at step {n} · {done} of {all} steps done", { n: String(stopped.n), ...n });
  return t("Running · {done} of {all} steps done", n);
}

/** A step in a few words: its title, or (older plans) its first sentence. */
export function stepTitle(s: Pick<GoalPlanStep, "title" | "what">): string {
  if (s.title) return tx(s.title);
  const what = tx(s.what).trim();
  return (/^[^\n]+?[.!?。](?=\s|$)/.exec(what)?.[0] ?? what.split("\n")[0]!).replace(/[.。]$/, "");
}

/** The plan in two parts, when its one-time steps all come before the repeating ones; else null (one list, in order). */
export function planParts<S extends Pick<GoalPlanStep, "repeats">>(p: { steps: S[]; when?: string }): { once: S[]; again: S[] } | null {
  if (!p.when) return null;
  const at = p.steps.findIndex((s) => s.repeats);
  if (at <= 0 || p.steps.slice(at).some((s) => !s.repeats)) return null;
  return { once: p.steps.slice(0, at), again: p.steps.slice(at) };
}

/** A repeat's saved words with its times as Work › Schedules shows them: "Thursdays 10:00" → "Thursdays 10:00 AM". */
export const whenShown = (when: string): string => tx(when).replace(/\b\d{1,2}:\d{2}\b(?! ?[AP]M)/g, (x) => fmtClock(x));

/** Which other AI answered when Claude's plan limit was reached ("Codex"); undefined: none did. */
export function answeredInstead(a: Pick<ChiefAsk, "state" | "usage" | "by">): string | undefined {
  if (a.usage !== "limit" || a.state !== "done" || !a.by) return undefined;
  const name = a.by.split(" · ")[0]!.trim();
  return !name || /^claude code/i.test(name) ? undefined : name;
}
