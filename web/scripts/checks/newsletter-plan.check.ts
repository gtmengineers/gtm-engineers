// Checks: what's planned in an issue (from a chat) is what's shown, edited, approved and written, each issue
// its own; ideas are only added when asked. And the day and hour it goes out, whichever way an older one was saved.
// Run: npm run check:merge -- newsletter-plan (web/).
import assert from "node:assert/strict";

process.env.NEXT_PUBLIC_APP_MODE = "live";
(globalThis as any).window = { addEventListener() {} };
(globalThis as any).document = { addEventListener() {}, visibilityState: "visible" };
const sent: any[] = [];
(globalThis as any).fetch = async (url: string, init?: { body?: string }) => {
  if (url !== "/api/newsletter") return Response.json({ error: "no" }, { status: 500 });
  const b = JSON.parse(init!.body!); sent.push(b); return Response.json({ campaignId: "c1", state: "scheduled", sendAt: b.sendAt });
};
const { gtm } = await import("../../src/lib/gtm");
const { gtmNow, set } = await import("../../src/lib/gtm/state");
const { issueSource } = await import("../../src/lib/gtm/livewrite");
const { pushLive, sendIso } = await import("../../src/lib/gtm/nlsend");
const issue = (id: string) => gtmNow().newsletter.issues.find((i) => i.id === id)!;
/** As the server saves an issue planned in a chat. */
const planned = (id: string, no: number, plan: object, more: object = {}) => ({ id, no, subject: "", preview: "", subjectOptions: [], to: { segment: "Everyone", count: 0 }, from: { name: "", email: "" }, sendAt: "", state: "plan", plan: { cta: "", ...plan }, blocks: [], flags: [], log: [], ...more }) as any;

set((g) => {
  g.newsletter.tool = { name: "Kit", key: "kit", audience: "All", count: 5 } as any; g.newsletter.setup = "done"; g.newsletter.time = "09:00";
  g.newsletter.ideas = [{ id: "x", text: "A ticked idea", from: "You", on: true }];
  g.newsletter.issues = [
    planned("a", 1, { lead: "Our Series A", items: ["Hiring", "Roadmap"], about: "our Series A, thank the customers" }),
    planned("b", 2, { lead: "Pricing", items: ["Plans"] }),
    planned("old", 3, { lead: "", items: [] }),
  ];
});

// Two planned at once: approving one writes its own items, never the ideas, and leaves the other alone.
gtm.approveIssuePlan("a");
assert.deepEqual([issue("a").plan.lead, issue("a").plan.items, issue("a").state], ["Our Series A", ["Hiring", "Roadmap"], "writing"]);
const src = issueSource(issue("a"));
for (const x of ["Our Series A", "Hiring", "Roadmap", "thank the customers"]) assert.ok(src.includes(x), x);
assert.ok(!src.includes("A ticked idea"));
assert.deepEqual([issue("b").plan.lead, issue("b").plan.items, issue("b").state], ["Pricing", ["Plans"], "plan"]);

// Edited, added to, a new lead, one taken out: that is what's approved.
gtm.addPlanItem("b", "A ticked idea"); gtm.addPlanItem("b", "Q&A"); gtm.editPlanItem("b", 1, "Plans for small teams"); gtm.leadPlanItem("b", 3); gtm.editPlanItem("b", 1, " ");
gtm.approveIssuePlan("b");
assert.deepEqual([issue("b").plan.lead, issue("b").plan.items], ["Q&A", ["Plans for small teams", "A ticked idea"]]);

// An issue with nothing in it yet (planned in the app, or before this): the ticked ideas, as before.
gtm.approveIssuePlan("old");
assert.deepEqual([issue("old").plan.lead, issue("old").plan.items], ["A ticked idea", []]);

// Written again: the same plan, approved again, stays the same.
set((g) => { g.newsletter.issues[0]!.state = "plan"; });
gtm.approveIssuePlan("a");
assert.deepEqual([issue("a").plan.lead, issue("a").plan.items, issue("a").plan.about], ["Our Series A", ["Hiring", "Roadmap"], "our Series A, thank the customers"]);

// The day, at the newsletter's hour; its own hour when one was given; a day saved as a full time.
const at = (h: string) => new Date(`2027-01-06T${h}:00`).toISOString();
const when = (v: object) => sendIso(planned("t", 9, {}, v));
assert.equal(when({ sendAt: "2027-01-06" }), at("09:00"));
assert.equal(when({ sendAt: "2027-01-06", sendTime: "15:30" }), at("15:30"));
assert.equal(when({ sendAt: "2027-01-06T14:00:00.000Z" }), at("09:00"));
assert.throws(() => when({ sendAt: "" }), /Pick a send time/);
set((g) => { g.newsletter.issues[0]!.sendAt = "2027-01-06T14:00:00.000Z"; g.newsletter.issues[0]!.state = "review"; });
await pushLive("a");
assert.deepEqual([sent[0].sendAt, issue("a").state], [at("09:00"), "scheduled"]);

console.log("newsletter plan: ok");
process.exit(0);
