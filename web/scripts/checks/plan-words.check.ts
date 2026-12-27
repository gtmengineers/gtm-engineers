// A plan whose step stopped never says "Running"; plan times read like Work's; the Claude limit card never says to wait
// when another AI has already answered.
import assert from "node:assert/strict";
import { answeredInstead, planState, whenShown } from "../../src/components/agent-frame/plan-words";

type P = Parameters<typeof planState>[0];
const plan = (state: P["state"], ...steps: string[]) => planState({ state, steps: steps.map((s, i) => ({ n: i + 1, state: s })) } as unknown as P);
assert.equal(plan("running", "done", "running"), "Running · 1 of 2 steps done");
assert.equal(plan("running", "waiting", "todo"), "Running · 0 of 2 steps done");
assert.equal(plan("running", "done", "failed", "todo"), "Stopped at step 2 · 1 of 3 steps done");
assert.equal(plan("running", "failed", "running"), "Running · 0 of 2 steps done");   // tried again further on
assert.equal(plan("paused", "failed"), "Paused");
assert.equal(plan("done", "done"), "Done");

assert.equal(whenShown("Thursdays 10:00"), "Thursdays 10:00 AM");
assert.equal(whenShown("Thursdays 09:00 and 15:00"), "Thursdays 9:00 AM and 3:00 PM");
assert.equal(whenShown("Weekdays 9:00 AM"), "Weekdays 9:00 AM");
assert.equal(whenShown("Every hour"), "Every hour");

assert.equal(answeredInstead({ state: "done", usage: "limit", by: "Codex · GPT-5" }), "Codex");
assert.equal(answeredInstead({ state: "done", usage: "limit", by: "Claude Code · Claude Opus" }), undefined);
assert.equal(answeredInstead({ state: "failed", usage: "limit" }), undefined);
assert.equal(answeredInstead({ state: "done", usage: "extra_usage", by: "Codex · GPT-5" }), undefined);
console.log("plan words: ok");
