// Outbound, LinkedIn, Newsletter and PR (part 3b-3): approvals, saved plans and lists, the jobs that find,
// enrich, send, poll replies, plan and post (all off: recorded answers and dry runs), and the demo-only Newsletter and
// PR jobs refusing for a real company.
//
// Intended differences (app bugs not copied):
// - linkedin.publishDue: the app leaves a post "Scheduled", so every run posts it again (a double post once posting
//   is live). Rust marks a done post: "Posted" when live, and `dryRunAt` on a dry run so the next run skips it. Seen
//   as: the second "linkedin.publishDue" in a row (app: the same 3 posts again; Rust: "No posts due"), the jobs table,
//   and linkedin.WEEK carrying dryRunAt until planWeek replaces the week.
// - outbound.pollReplies: two approved drafts to the same person (d2, d2b) put the same reply key twice in one write,
//   which the database refuses, so the app's run fails. Rust keeps one reply per key (the last). Seen as: the
//   pollReplies jobs, outbound.REPLIES, trigger events and the reply cards on Work.
export const people = { e: "editorob@example.com", v: "viewerob@example.com" };
export const kinds = ["outbound.%", "linkedin.%", "newsletter.%", "pr.%"];
export const rustTasks = ["b_run"];
// Fresh stamps (a saved list's id, a new post's id) and times of day can't match between the two runs.
export const norm = (s) => s
  .replace(/legal-q1-[0-9a-z]{4}/g, "legal-q1-<t>")
  .replace(/new-[0-9a-z]{8}/g, "new-<t>")
  .replace(/[A-Z][a-z]{2} \d{1,2}, \d{1,2}:\d{2} [AP]M/g, "<when>")
  .replace(/"dryRunAt":"[^"]+"/g, '"dryRunAt":"<t>"');
export const presses = () => [
  // Approvals and the campaign plan
  ["v", "outbound.approveDrafts", {}],
  ["x", "outbound.approveDrafts", {}],
  ["o", "outbound.approveDrafts", { ids: ["d1", 7] }],
  ["e", "outbound.approveDrafts", {}],
  ["o", "outbound.saveCampaignPlan", { name: "x" }],
  ["o", "outbound.saveCampaignPlan", { steps: [{ subject: "Hi", body: "B", delayDays: 3 }], name: "  Q1 plan  " }],
  ["e", "outbound.saveCampaignPlan", { steps: [], name: "ignored" }],
  ["e", "outbound.approveCampaignPlan", {}],
  // Emails, sending and replies
  ["o", "outbound.enrich", { ids: ["l1", "l5"] }, "wait"],
  ["o", "outbound.enrich", "not json", "wait"],
  ["o", "outbound.send", {}, "wait"],
  ["o", "outbound.send", { campaign: "  " }, "wait"],
  ["e", "outbound.pollReplies", {}, "wait"],
  ["e", "outbound.pollReplies", {}, "wait"],
  // Finding and saving a list
  ["o", "outbound.saveFound", { name: "  " }],
  ["o", "outbound.saveFound", { name: "Legal Q1!" }],
  ["o", "outbound.findLeads", { icp: "icp1", limit: 7 }, "wait"],
  ["o", "outbound.saveFound", { name: "Legal Q1!" }],
  ["o", "outbound.findLeads", { mode: "companies", limit: "x" }, "wait"],
  ["o", "outbound.findLeads", { icp: "icp2", limit: 2 }, "wait"],
  ["o", "frame.runSchedule", { id: "o.find" }, "wait"],
  // LinkedIn
  ["o", "linkedin.approvePost", { id: "w-a" }],
  ["o", "linkedin.approvePost", { id: "w-a" }],
  ["o", "linkedin.approvePost", { id: "w-c" }],
  ["o", "linkedin.approvePost", { id: "zz" }],
  ["v", "linkedin.savePost", { id: "w-a", text: "x" }],
  ["o", "linkedin.savePost", { text: "x" }],
  ["o", "linkedin.savePost", { id: "w-a", text: "New text" }],
  ["o", "linkedin.publishDue", {}, "wait"],
  ["o", "linkedin.publishDue", {}, "wait"],
  ["o", "linkedin.planWeek", { voice: { about: "We help legal teams", tone: 5, pillars: ["a", { x: 1 }, null] } }, "wait"],
  ["o", "linkedin.writePost", { id: "w-1" }, "wait"],
  ["e", "linkedin.writePost", { about: "Hiring news" }, "wait"],
  ["o", "frame.runSchedule", { id: "l.week" }, "wait"],
  ["o", "linkedin.publishDue", {}, "wait"],
  // Newsletter and PR: a real company does these in its own panels
  ["o", "newsletter.plan", {}],
  ["o", "newsletter.send", {}],
  ["o", "pr.findIdeas", {}],
  ["o", "pr.findJournalists", {}],
  ["o", "pr.findPodcasts", {}],
  ["o", "pr.checkCoverage", {}],
  ["v", "pr.checkCoverage", {}],
  ["o", "frame.runSchedule", { id: "p.ideas" }, "wait"],
  ["o", "frame.runSchedule", { id: "n.send" }, "wait"],
  ["o", "pr.dismissIdea", { id: "i2" }],
  ["o", "pr.dismissIdea", { id: "i2" }],
  ["e", "pr.restoreIdea", { id: "i1" }],
  ["o", "pr.restoreIdea", {}],
];
export const tables = {
  records: `select area, kind, key, doc, sort from wh.records where company_id = '$C' and area in ('outbound', 'linkedin', 'pr', 'newsletter') order by kind, key`,
  needs: `select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, action, alt_action, done_at is not null as done from needs_attention where company_id = '$C' order by id`,
  jobs: `select kind, why, schedule_id, input, state, progress, note, error, provider, cost_usd::float as cost, attempts, created_by::text from jobs where company_id = '$C' order by created_at, kind, input::text`,
  events: `select kind, source, ref, data from trigger_events where company_id = '$C' order by id`,
  schedules: `select id, last_status, last_job is not null as ran from agent_schedules where company_id = '$C' order by id`,
};
