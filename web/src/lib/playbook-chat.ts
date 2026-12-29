// Building a playbook is a conversation. Pure, shared by the page and the tests: what you've
// said so far → the chief of staff's next message, with quick replies. Answers to its questions are kept as labelled
// lines under your words ("Budget: $300,000"), so the server reads the same goal from the same text.
import { coverCheck, goalName, goalQuestions, readGoal, short$, shortDate, type Goal } from "./goals";
import { customSteps, editSteps, readPlaybook, stepOf, type PStep } from "./playbooks";
import type { Picked } from "./any-goal";

export type Said = { text: string; /** The question it answered ("Budget"), if any. */ field?: string; /** A quick reply's own line. */ line?: string; act?: "steps" | "build" };
export type Reply = { label: string; line?: string; act?: "steps" | "build" };
export type AgentTurn = { text: string[]; replies: Reply[]; steps?: PStep[]; /** The question this turn asks: a typed answer becomes "<field>: <words>". */ field?: string; ready?: boolean;
  /** Any goal: the page asks the company's AI which plays fit this goal (chief.pickPlays), then asks for the turn again. */ pick?: string };

/** All you've said as one text: the first message, then each answer or change on its own line. */
export function fullText(said: Said[]): string {
  return said.filter((x) => !x.act).map((x, i) => (i === 0 ? x.text : x.line ?? (x.field ? `${x.field}: ${x.text}` : x.text))).join("\n").trim();
}

const OPENERS: Record<Goal["kind"], string> = {
  revenue: "Good goal. A few quick questions so I can tell you what it takes.",
  meetings: "Good goal. Two quick questions first.",
  followers: "Nice. A couple of quick questions so the plan fits where you are.",
  ads: "Got it. A couple of questions before I plan the spend.",
  influencers: "Good, let's find the right people. Two quick questions first.",
  custom: "Good goal. A couple of quick questions, then I'll look at which of our plays can get you there.",
};

/** The chief of staff's next message. `picked`: the plays picked for an "any goal" (asked for with `pick`). */
export function nextTurn(said: Said[], now = new Date(), picked?: Picked): AgentTurn {
  const t = turnFor(said, now, picked);
  // A change typed in words ("change the target to 10 podcasts"): say it landed, then carry on.
  const last = said.at(-1);
  if (said.length > 1 && last && !last.act && !last.field && !last.line) {
    const before = readGoal(fullText(said.slice(0, -1)), now), after = readGoal(fullText(said), now);
    if (before && after && (before.target !== after.target || before.by !== after.by || before.budget !== after.budget)) {
      const what = [before.target !== after.target && `the goal is now “${goalName(after)}”`, before.by !== after.by && after.by && `the date is ${shortDate(after.by)}`, before.budget !== after.budget && `the budget is ${after.budget ? `$${after.budget.toLocaleString("en-US")}` : "none"}`].filter(Boolean);
      if (what.length) return { ...t, text: [`Done: ${what.join(", ")}.`, ...t.text] };
    }
  }
  return t;
}
function turnFor(said: Said[], now: Date, picked?: Picked): AgentTurn {
  const full = fullText(said);
  const last = said.at(-1);
  const g = readGoal(full, now);
  if (!g) {
    // People playbooks (steps in words): say how it was read, show the steps, then build.
    const r = readPlaybook(full);
    const yes = r.steps.filter((s) => s.can === "yes").length, partly = r.steps.filter((s) => s.can === "partly").length, no = r.steps.filter((s) => s.can === "no").length;
    if (!r.steps.length) return { text: ["I couldn't find a goal or steps in that yet. Tell me what you want to happen: a goal with a number and a date (\"$2M in pipeline by June\"), or the steps one by one."], replies: [] };
    return { text: [`Here's how I read it: ${[yes && `${yes} step${yes > 1 ? "s" : ""} I can run`, partly && `${partly} I can partly do`, no && `${no} I can't do yet`].filter(Boolean).join(", ")}. Tell me anything to change, or build it.`], steps: r.steps, replies: [{ label: "Build the playbook", act: "build" }], ready: true };
  }
  // A number that looks off: check right away, before planning on it.
  if (g.kind === "revenue" && g.dealSize && g.dealSize < 500 && !/Deal size:[^\n]*\(sure\)/.test(full)) {
    return { text: [`Just checking: a usual deal of ${short$(g.dealSize)}? Most B2B deals are $5k or more, and it changes the plan a lot.`], replies: [{ label: `I meant ${short$(g.dealSize * 1000)}`, line: `Deal size: $${g.dealSize * 1000}` }, { label: `Yes, ${short$(g.dealSize)}`, line: `Deal size: $${g.dealSize} (sure)` }], field: "Deal size" };
  }
  // After the steps: words that don't change the goal's numbers change the steps.
  const stepsAt = said.findIndex((x) => x.act === "steps");
  if (stepsAt >= 0 && last && !last.act && !last.field && !last.line) {
    const before = readGoal(fullText(said.slice(0, -1)), now);
    const same = before && before.target === g.target && before.budget === g.budget && before.by === g.by && before.start === g.start && before.dealSize === g.dealSize;
    if (same) return stepsTurn(full, g, stepWords(said), true, picked);
  }
  const qs = goalQuestions(full, now);
  // A typed answer that didn't land: say so and ask again, gently.
  const missedAgain = last?.field && qs[0]?.field === last.field;
  if (qs.length) {
    const q = qs[0]!;
    const first = said.length === 1;
    return { text: [...(first ? [`${OPENERS[g.kind]} Tap an answer, or type your own.`] : missedAgain ? ["I didn't quite catch that."] : []), q.ask], replies: q.picks.map((p) => ({ label: p.label, line: `${q.field}: ${p.value}` })), field: q.field };
  }
  if (g.kind === "custom" && !picked) return { text: ["Let me look at which of our plays can do this…"], replies: [], pick: full };
  if (last?.act === "steps" || last?.act === "build") return stepsTurn(full, g, stepWords(said), false, picked);
  const c = g.kind === "custom" ? coverCheck(g, customSteps(g, picked!).filter((x) => x.step !== "g.review.custom").map((x) => ({ name: x.step ? stepOf(x.step)?.label ?? x.says : x.says, can: x.can, agent: x.agent ?? undefined, why: x.why })), now) : g.check;
  if (!c) return stepsTurn(full, g, "", false, picked);
  const why = c.math.length ? `Roughly: ${c.math.join(" → ")}.` : "";
  const goOn: Reply = { label: c.verdict === "possible" ? "Show me the steps" : "Keep the goal, plan the best path", act: "steps" };
  const opts = c.options.map((o) => ({ label: o.label, line: o.say }));
  if (c.verdict === "possible") return { text: [c.line, ...(c.math.length ? [`Roughly: ${c.math.join(" → ")}.`] : []), "Shall I lay out the steps?"], replies: [goOn] };
  if (g.kind === "custom") return { text: [c.verdict === "no" && !c.math.length ? `I'll be straight with you: ${c.line.charAt(0).toLowerCase()}${c.line.slice(1)}` : c.line, ...(c.math.length ? [`Roughly: ${c.math.join(" → ")}.`] : []),
    "The parts I can't run stay on the list so nothing's forgotten; our team can look at building them. Tell me more about how you'd do it, or see the steps."], replies: [{ label: "Show me the steps", act: "steps" }] };
  if (c.verdict === "stretch") return { text: [`${c.line}`, why, "A few things would make it more comfortable, or we can keep it as it is and I'll plan the best path."].filter(Boolean), replies: [...opts, goOn] };
  return { text: [`It's an ambitious goal, and that's fine. To be straight with you: ${c.line.charAt(0).toLowerCase()}${c.line.slice(1)}`, why, "Here's what would get you closer. Pick one, tell me something else, or keep the goal and I'll plan the best path anyway."].filter(Boolean), replies: [...opts, goOn] };
}

/** Words said after the steps were shown that change the steps (not the goal's numbers): applied when it's built. */
export function stepWords(said: Said[]): string {
  const at = said.findIndex((x) => x.act === "steps");
  return at < 0 ? "" : said.slice(at + 1).filter((x) => !x.act && !x.field && !x.line).map((x) => x.text).join("\n");
}

function stepsTurn(full: string, g: Goal, words = "", changed = false, picked?: Picked): AgentTurn {
  const base = readPlaybook(full, undefined, new Date(), picked);
  const steps = words ? editSteps({ steps: base.steps }, { keys: base.steps.map((s) => s.key), words, plays: g.kind === "custom" }) : base.steps;
  const added = [...steps].reverse().find((s) => !base.steps.some((b) => b.key === s.key)) ?? steps.at(-1);
  const lead = changed ? (added?.can === "no" ? `I added it, but I can't do that part yet: ${(added.why ?? "no tool for it yet").replace(/^./, (c) => c.toLowerCase()).replace(/\.$/, "")}. Our team can look at it.` : "Done, I added it.") : `Here's how I'd run "${goalName(g)}". Tell me any change in words, or build it; you can change steps after too.`;
  return { text: [lead], steps, replies: [{ label: "Build the playbook", act: "build" }], ready: true };
}
